//! The boxes (BL-3011; design 0.6.0-growing-team section 4): one screen, the party on the left and the
//! shown box as a 6 by 5 grid on the right, one field for the cursor (left of the grid's first column is the
//! party). A on a Pokémon: MOVE, SUMMARY, ITEM, WITHDRAW (in a box) or DEPOSIT (in the party), RELEASE, CANCEL. MOVE picks it up;
//! A puts it down on an empty place or swaps it with the one there; B puts it back; LB / RB (Q / E) change
//! the box, also while one is held. B with nothing held goes back to the POKéMON screen. The last Pokémon
//! that can fight never leaves the party, a full party refuses WITHDRAW and a full box DEPOSIT, with
//! FireRed's lines. SUMMARY is the POKéMON screen's Summary of that Pokémon (a boxed one too); up and down there step through the
//! box's Pokémon (the party's, for a party place) and B comes back to the one it stopped on. RELEASE asks "Release this POKéMON?"
//! (YES or NO, FireRed's lines) and never lets the last Pokémon that can fight go. ITEM is the PC's item menu for the Pokémon
//! (pokemon_storage_system_data.c 1809-1856 SetMenuTextsForItem): GIVE for one holding nothing (the BAG picks the item), TAKE for one
//! holding an item (it goes back into the BAG), neither for an EGG, TAKE not for a MAIL. Opened from the POKéMON screen (Y, or X on the keyboard), the boxes keep a Pokémon's
//! HP, status and PP (N-4); the Pokémon Center's PC, FireRed's way, comes with its own step.
use super::persistence::Session;
use super::ui_icons::{Icon, Icons};
use super::ui_parts::{self as parts, CardInfo, CardState, Kit};
use super::ui_tokens::{self as t, Accent, Fonts};
use bevy::input::gamepad::GamepadButton as Gb;
use bevy::prelude::*;
use firered_native_prototype::core::{Data, State, BoxRefusal, Pokemon, ReleaseAt, IN_BOX_COUNT, TOTAL_BOXES_COUNT};
use firered_native_prototype::held_items::{self, At};
use std::collections::VecDeque;

const COLS: usize = 6;
const ROWS: usize = 5;
const PARTY: usize = 6;

/// What the boxes handed a trade's chooser (D-566): a party slot, or a place (box, slot) of a box.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Pick {
    Party(usize),
    Box(usize, usize),
}

/// A place the cursor can be: a party slot (0-5, maybe empty) or a slot of the shown box (0-29).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Place {
    Party(usize),
    Box(usize),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Dir {
    Up,
    Down,
    Left,
    Right,
}

/// One step of the cursor (the navigation table): up and down wrap in the party and in a grid column;
/// right of the party is the grid's first column (same row, the party's sixth goes to the last row), left
/// of the first column is the party; left of the party and right of the last column stay.
pub(super) fn step(at: Place, d: Dir) -> Place {
    match (at, d) {
        (Place::Party(i), Dir::Up) => Place::Party((i + PARTY - 1) % PARTY),
        (Place::Party(i), Dir::Down) => Place::Party((i + 1) % PARTY),
        (Place::Party(i), Dir::Right) => Place::Box(i.min(ROWS - 1) * COLS),
        (Place::Party(i), Dir::Left) => Place::Party(i),
        (Place::Box(k), Dir::Up) => Place::Box((k + IN_BOX_COUNT - COLS) % IN_BOX_COUNT),
        (Place::Box(k), Dir::Down) => Place::Box((k + COLS) % IN_BOX_COUNT),
        (Place::Box(k), Dir::Left) if k % COLS == 0 => Place::Party(k / COLS),
        (Place::Box(k), Dir::Left) => Place::Box(k - 1),
        (Place::Box(k), Dir::Right) if k % COLS == COLS - 1 => Place::Box(k),
        (Place::Box(k), Dir::Right) => Place::Box(k + 1),
    }
}

/// The action buttons for a Pokémon at a place (FireRed's words).
pub(super) fn actions(at: Place) -> [&'static str; 6] {
    match at {
        Place::Party(_) => ["MOVE", "SUMMARY", "ITEM", "DEPOSIT", "RELEASE", "CANCEL"],
        Place::Box(_) => ["MOVE", "SUMMARY", "ITEM", "WITHDRAW", "RELEASE", "CANCEL"],
    }
}

const MOVE: usize = 0;
const SUMMARY: usize = 1;
const ITEM: usize = 2;
const STORE: usize = 3;
const RELEASE: usize = 4;

/// Where the cursor's Pokémon stands for the item rules.
fn item_at(box_id: usize, at: Place) -> At {
    match at {
        Place::Party(i) => At::Party(i),
        Place::Box(k) => At::Box(box_id, k),
    }
}

/// The ITEM menu's words (SetMenuTextsForItem, pokemon_storage_system_data.c 1809-1856, not moving an item): GIVE for a Pokémon holding
/// nothing; for one holding an item, TAKE (FireRed's BAG word: the item into the BAG) unless it is a MAIL, then INFO; and CANCEL. An EGG (or an
/// empty place) has none. FireRed's TAKE (the item into the hand, for MOVE ITEMS) is not built: the owner's ITEM button puts it in the BAG.
pub(super) fn item_words(data: &Data, state: &State, at: At) -> Vec<&'static str> {
    match (held_items::mon_at(state, at), held_items::held_at(state, at)) {
        (None | Some(true), _) => Vec::new(),
        (Some(false), None) => vec!["GIVE", "CANCEL"],
        (Some(false), Some(item)) if held_items::is_mail(data, item) => vec!["INFO", "CANCEL"],
        (Some(false), Some(_)) => vec!["TAKE", "INFO", "CANCEL"],
    }
}

/// TAKE (Task_ItemToBag, pokemon_storage_system_tasks.c 1480-1520): the item goes into the BAG with SE_SELECT and "Placed item in the BAG.",
/// or SE_FAILURE and "The BAG is full."; either line closes on A, B or the D-pad. The menu offers TAKE only to a holder, so a Pokémon holding
/// nothing here is an error, not a line.
fn take_item(screen: &mut BoxesScreen, data: &Data, state: &mut State, at: At) -> Result<(), String> {
    let (sound, line) = match held_items::take_at(data, state, at) {
        held_items::Take::NotHolding => return Err(format!("TAKE in the boxes found nothing held at {at:?}: the ITEM menu offers TAKE only to a holder.")),
        held_items::Take::BagFull(_) => ("menu.refuse", held_items::PC_BAG_FULL_LINE),
        held_items::Take::Took(_) => ("menu.confirm", held_items::PLACED_IN_BAG_LINE),
    };
    super::sound_device::ask(sound);
    screen.line = Some(line.to_string());
    screen.pad_closes = true;
    Ok(())
}

/// INFO (Task_ShowItemInfo, pokemon_storage_system_tasks.c 1570-1610): SE_WIN_OPEN, the held item's description (PrintItemDescription,
/// pokemon_storage_system_misc.c 1139-1150), and SE_WIN_OPEN again when A, B or the D-pad closes it.
fn item_info(screen: &mut BoxesScreen, data: &Data, state: &State, at: At) -> Result<(), String> {
    let item = held_items::held_at(state, at).ok_or_else(|| format!("INFO in the boxes found nothing held at {at:?}: the ITEM menu offers INFO only to a holder."))?;
    super::sound_device::ask("menu.open");
    screen.line = Some(super::bag_screen::item_description(data, item, false));
    screen.pad_closes = true;
    screen.close_sound = Some("menu.open");
    Ok(())
}

/// FireRed's lines for RELEASE (strings.c gText_ReleaseThisPokemon, gText_PkmnWasReleased, gText_ByeByePkmn).
pub(super) const RELEASE_ASK: &str = "Release this POKéMON?";
pub(super) fn released_line(name: &str) -> String {
    format!("{name} was released.")
}
/// gText_FourEllipsesExclamation (its two-dot ellipses are the font's "…" here): what FireRed says when a Pokémon that cannot go comes back.
const SURPRISE_LINE: &str = "… … … … …!";
fn release_at(box_id: usize, at: Place) -> ReleaseAt {
    match at {
        Place::Party(i) => ReleaseAt::Party(i),
        Place::Box(k) => ReleaseAt::Box(box_id, k),
    }
}
pub(super) fn bye_line(name: &str) -> String {
    format!("Bye-bye, {name}!")
}

/// The Summary being shown for the boxes: the Pokémon of a box in the party's place (the party kept here, nothing is written
/// meanwhile: persistence::PARTY_LENT) or the party's own; `slots` are the box places of the list the summary steps through.
pub(super) struct View {
    stash: Option<Vec<Pokemon>>,
    slots: Vec<usize>,
    /// The POKéMON screen the boxes were opened from, when it was open under them: its cursor, to put it back.
    team_was: Option<usize>,
}

/// FireRed's line for a refusal (strings.c).
pub(super) fn refusal_line(r: BoxRefusal) -> &'static str {
    match r {
        BoxRefusal::LastFighter => "That's your last POKéMON!",
        BoxRefusal::Egg => "You can't release an EGG.",
        BoxRefusal::Mail => "Please remove the MAIL.",
        BoxRefusal::MailStore => "MAIL can't be stored!",
        BoxRefusal::HmUser => "",
        BoxRefusal::PartyFull => "Your party's full!",
        BoxRefusal::BoxFull => "The BOX is full.",
        BoxRefusal::Empty => "",
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Shown {
    pub box_name: String,
    pub count: usize,
    /// The party's names in order, and the shown box's slots (name or empty).
    pub party: Vec<String>,
    pub slots: Vec<Option<String>>,
    pub cursor: Option<Place>,
    pub held: Option<(usize, Place)>,
    pub actions: Option<(Vec<String>, usize)>,
    pub line: String,
    pub release: Option<bool>,
    pub prompts: Vec<(String, String)>,
}

#[derive(Resource)]
pub(super) struct BoxesScreen {
    pub open: bool,
    pub just_closed: bool,
    pub box_id: usize,
    pub cursor: Place,
    /// The held Pokémon's box (for a box place) and place.
    pub held: Option<(usize, Place)>,
    pub actions: Option<usize>,
    pub line: Option<String>,
    /// The line closes on the D-pad too, not only A or B (Task_ItemToBag and Task_ShowItemInfo read A_BUTTON | B_BUTTON | DPAD_ANY).
    pub pad_closes: bool,
    /// The sound the line asks for when it closes (INFO's window: SE_WIN_OPEN as it slides out).
    pub close_sound: Option<&'static str>,
    /// The lines after the one in `line`, said one by one with A or B (RELEASE's "Bye-bye").
    pub later: VecDeque<String>,
    /// "Release this POKéMON?" with YES highlighted when true (FireRed starts on NO).
    pub release: Option<bool>,
    /// ITEM was chosen: the small menu's highlighted word (GIVE or TAKE, CANCEL); the action list stays under it, on ITEM.
    pub item_menu: Option<usize>,
    /// GIVE was chosen for this Pokémon: the BAG opens to pick the item (bag_screen.rs, `pc_give`) and the boxes come back with `resume`.
    pub want_bag: Option<At>,
    /// The BAG is up to pick GIVE's item: the boxes are put away but still hold the keys from the screens under them (FireRed has no
    /// screen under the BAG here: FreePokeStorageData, then GoToBagMenu(ITEMMENULOCATION_PCBOX), pokemon_storage_system_tasks.c), until
    /// `resume`.
    pub bag_pick: bool,
    /// SUMMARY was chosen: `controls` opens the summary screen for the Pokémon at the cursor.
    want_summary: bool,
    /// The Summary is open over the boxes.
    pub(super) view: Option<View>,
    /// The boxes keep HP, status and PP (opened from the menu, N-4).
    pub keep: bool,
    /// Opened by a trade's chooser (D-566): A on a Pokémon hands it to the chooser (`picked`) and shuts the boxes.
    pub choosing: bool,
    pub picked: Option<Pick>,
    pub root: Option<Entity>,
    drawn: Option<String>,
    pub shown: Shown,
}

impl Default for BoxesScreen {
    fn default() -> Self {
        Self { open: false, just_closed: false, box_id: 0, cursor: Place::Party(0), held: None, actions: None, line: None, pad_closes: false, close_sound: None, later: VecDeque::new(), release: None, item_menu: None, want_bag: None, bag_pick: false, want_summary: false, view: None, keep: true, choosing: false, picked: None, root: None, drawn: None, shown: Shown::default() }
    }
}

impl BoxesScreen {
    pub fn blocks_field(&self) -> bool {
        self.open || self.just_closed || self.bag_pick
    }
    /// The Summary is up over the boxes (the POKéMON screen has the keys then).
    pub fn viewing(&self) -> bool {
        self.view.is_some()
    }
    /// Whether the boxes answer this frame's A (`menu.confirm`) or B (`menu.back`) with their own sound, or with none, so menu_sounds
    /// plays no SE_SELECT for it. Read before the keys are (menu_sounds::update runs ahead of `controls`).
    /// - ITEM's menu: FireRed's HandleMenuInput (pokemon_storage_system_data.c 2122-2156) plays nothing for A; each answer plays its own
    ///   (Task_OnSelectedMon, pokemon_storage_system_tasks.c 1037-1048: Task_ItemToBag SE_SELECT or SE_FAILURE, Task_ShowItemInfo SE_WIN_OPEN,
    ///   GIVE2 and CANCEL none). B there is HandleMenuInput's SE_SELECT, menu_sounds' own.
    /// - A on ITEM in the list opens that menu with SE_SELECT (Task_OnSelectedMon state 0, 941), asked by `press_a`; an EGG has no menu
    ///   and A does nothing (SetSelectionMenuTexts is FALSE, pokemon_storage_system_data.c 1252).
    /// - TAKE's and INFO's lines close on A, B or the D-pad with no SE_SELECT (Task_ItemToBag 1505-1520; Task_ShowItemInfo 1593-1598 plays
    ///   SE_WIN_OPEN, asked by `controls` as the line's `close_sound`).
    pub fn answers_itself(&self, hook: &str) -> bool {
        if !self.open || self.view.is_some() {
            return false;
        }
        if self.line.is_some() {
            return self.pad_closes && matches!(hook, "menu.confirm" | "menu.back");
        }
        if self.release.is_some() {
            return false;
        }
        // B that leaves the storage is SE_PC_OFF alone (`controls`).
        if hook == "menu.back" && self.item_menu.is_none() && self.actions.is_none() {
            return self.held.is_none() && !self.choosing;
        }
        hook == "menu.confirm" && (self.item_menu.is_some() || self.actions == Some(ITEM))
    }
    /// The BAG picked (or B went back): the boxes are back as they were. GIVE says nothing (GiveChosenBagItem,
    /// pokemon_storage_system_tasks.c 2086-2100: the item is on the Pokémon and the boxes reopen).
    pub fn resume(&mut self) {
        self.open = true;
        self.bag_pick = false;
        self.actions = None;
        self.item_menu = None;
        self.line = None;
    }
    pub fn open_from_menu(&mut self) {
        self.open_keeping(true);
    }
    /// A trade's chooser (D-566): the boxes to choose one Pokémon from; the PC's other actions are not offered.
    pub fn open_for_choice(&mut self) {
        *self = Self { open: true, keep: true, choosing: true, box_id: self.box_id, ..Self::default() };
    }
    /// `keep`: the boxes keep a Pokémon's condition (N-4); false is FireRed's PC, which heals.
    pub fn open_keeping(&mut self, keep: bool) {
        *self = Self { open: true, keep, box_id: self.box_id, ..Self::default() };
    }
}

/// A Pokémon Center's PC (BL-3011): FireRed's "{PLAYER} booted up the PC.", then straight into the boxes. The
/// boxes keep a Pokémon's condition here too while the boxes keep it from the menu (N-4; the Rules row
/// that turns this off, and FireRed's healing with it, comes with the Rules group).
pub(super) fn pc(mut sim: ResMut<super::Simulation>, mut screen: ResMut<BoxesScreen>, session: Res<Session>, mut waiting: Local<bool>) {
    if std::mem::take(&mut sim.game.pending_pc) {
        sim.game.dialogue = Some((String::new(), vec![format!("{} booted up the PC.", session.state.player_name())], 0));
        *waiting = true;
    }
    if *waiting && sim.game.dialogue.is_none() {
        *waiting = false;
        screen.open_keeping(session.state.rules().boxes_from_menu);
    }
}

/// Puts the held Pokémon down at the cursor (or swaps), as one of the core's box actions.
fn put_down(screen: &mut BoxesScreen, data: &Data, state: &mut State) -> Result<(), String> {
    let Some((from_box, from)) = screen.held.take() else { return Ok(()) };
    let (to_box, to) = (screen.box_id, screen.cursor);
    let party_len = state.party.len();
    // what the quest log is told of it: read before anything moves
    let told = quest_told(state, (from_box, from), (to_box, to));
    let refused = match (from, to) {
        (Place::Party(a), Place::Party(b)) => {
            if a < party_len && party_len > 0 {
                state.party.swap(a, b.min(party_len - 1));
            }
            None
        }
        (Place::Party(a), Place::Box(k)) => state.swap_party_box(data, a, to_box, k, screen.keep)?.err(),
        (Place::Box(j), Place::Party(b)) if b < party_len => state.swap_party_box(data, b, from_box, j, screen.keep)?.err(),
        (Place::Box(j), Place::Party(_)) => state.withdraw(data, from_box, j, screen.keep)?.err(),
        (Place::Box(j), Place::Box(k)) => state.swap_box_slots((from_box, j), (to_box, k)).err(),
    };
    if let Some(r) = refused {
        super::sound_device::ask("menu.refuse");
        screen.line = Some(refusal_line(r).to_string());
    } else {
        state.quest_events.extend(told);
    }
    Ok(())
}

/// The species at a place of the box screen: `None` for an empty one.
fn species_at(state: &State, box_id: usize, at: Place) -> Option<u16> {
    match at {
        Place::Party(i) => state.party.get(i).map(|m| m.species),
        Place::Box(k) => state.storage.boxes.get(box_id).and_then(|b| b.get(k)).and_then(Option::as_ref).map(|b| b.species),
    }
    .filter(|s| *s != 0)
}

/// What the quest log is told of the held Pokémon going from one place to another (`quest_log_uses::box_event`).
fn quest_told(state: &State, from: (usize, Place), to: (usize, Place)) -> Option<(u16, Vec<u16>)> {
    let side = |(box_id, at): (usize, Place)| matches!(at, Place::Box(_)).then_some(box_id as u8);
    let moved = species_at(state, from.0, from.1)?;
    let there = if from == to { return None } else { species_at(state, to.0, to.1) };
    firered_native_prototype::quest_log_uses::box_event(side(from), side(to), moved, there)
}

/// A boxed Pokémon's name as the screen shows it.
fn boxed_name(data: &Data, b: &firered_native_prototype::core::BoxPokemon) -> String {
    if b.is_egg { "EGG".to_string() } else { b.nickname.clone().unwrap_or_else(|| super::team_screen::species_name(data, b.species)) }
}

/// SUMMARY: the Pokémon at the cursor, and the ones the Summary steps through. A boxed one is a copy in the party's place (the party
/// is kept in the View and nothing is written until it is back); a party place's own Summary shows the party as it stands.
/// Returns the View and the place in its list the Summary starts on.
fn lend(screen: &BoxesScreen, data: &Data, state: &mut State) -> Result<(View, usize), String> {
    match screen.cursor {
        Place::Party(i) => Ok((View { stash: None, slots: Vec::new(), team_was: None }, i)),
        Place::Box(k) => {
            let slots: Vec<usize> = (0..IN_BOX_COUNT).filter(|&j| state.storage.boxes[screen.box_id][j].is_some()).collect();
            let at = slots.iter().position(|&j| j == k).unwrap_or(0);
            let mons = slots
                .iter()
                .map(|&j| state.storage.boxes[screen.box_id][j].clone().expect("a filled place").into_pokemon(data))
                .collect::<Result<Vec<Pokemon>, String>>()?;
            let stash = std::mem::replace(&mut state.party, mons);
            Ok((View { stash: Some(stash), slots, team_was: None }, at))
        }
    }
}

/// The Summary closed: the party is back, and the cursor stands on the Pokémon the Summary stopped on (`last` in its list).
fn take_back(screen: &mut BoxesScreen, state: &mut State, last: usize) {
    let Some(view) = screen.view.take() else { return };
    match view.stash {
        Some(party) => {
            state.party = party;
            screen.cursor = Place::Box(view.slots.get(last).copied().unwrap_or(0));
        }
        None => screen.cursor = Place::Party(last.min(PARTY - 1)),
    }
    screen.actions = None;
}

/// YES on "Release this POKéMON?": the Pokémon at the cursor is gone, with FireRed's lines; the last that can fight stays.
fn release_here(screen: &mut BoxesScreen, data: &Data, state: &mut State) {
    let (box_id, at) = (screen.box_id, screen.cursor);
    let name = match at {
        Place::Party(i) => state.party.get(i).map(|m| super::battle_screen::party_name_of(data, m)),
        Place::Box(k) => state.storage.boxes[box_id][k].as_ref().map(|b| boxed_name(data, b)),
    };
    let done = state.release(data, release_at(box_id, at));
    match (done, name) {
        // RunCanReleaseMon said no (the last one that knows SURF or DIVE): FireRed says it was released, then "Surprise!" and it comes back.
        (Err(BoxRefusal::HmUser), Some(name)) => {
            screen.line = Some(released_line(&name));
            screen.later.push_back(SURPRISE_LINE.to_string());
        }
        (Ok(()), Some(name)) => {
            screen.line = Some(released_line(&name));
            screen.later.push_back(bye_line(&name));
        }
        (Err(r), _) => {
            super::sound_device::ask("menu.refuse");
            screen.line = Some(refusal_line(r).to_string());
        }
        _ => {}
    }
}

/// The keys: they do nothing while the screen is shut.
pub(super) fn controls(mut screen: ResMut<BoxesScreen>, mut session: ResMut<Session>, keys: Res<ButtonInput<KeyCode>>, mut team: Option<ResMut<super::team_screen::Team>>) {
    let screen = &mut *screen;
    screen.just_closed = false;
    if screen.view.is_some() {
        // The Summary has the keys; when it closes the party is back and the cursor stands on the Pokémon it stopped on.
        let (open, last) = team.as_ref().map_or((false, 0), |t| (t.open, t.cursor));
        if !open {
            let was = screen.view.as_ref().and_then(|v| v.team_was);
            take_back(screen, &mut session.state, last);
            session.party_lent = false;
            if let Some(t) = team.as_mut() {
                t.boxed = false;
                // The POKéMON screen the boxes were opened from is still under them: put it back where it was.
                if let Some(slot) = was {
                    t.reopen_at(slot);
                }
            }
        }
        return;
    }
    if !screen.open {
        return;
    }
    let pressed = |k: &[KeyCode]| k.iter().any(|k| keys.just_pressed(*k));
    let choose = pressed(&[KeyCode::Space, KeyCode::Enter]);
    let back = pressed(&[KeyCode::ShiftLeft, KeyCode::Backspace, KeyCode::Escape]);
    if screen.line.is_some() {
        let pad = screen.pad_closes && pressed(&[KeyCode::ArrowUp, KeyCode::KeyW, KeyCode::ArrowDown, KeyCode::KeyS, KeyCode::ArrowLeft, KeyCode::KeyA, KeyCode::ArrowRight, KeyCode::KeyD]);
        if choose || back || pad {
            screen.line = screen.later.pop_front();
            if screen.line.is_none() {
                screen.pad_closes = false;
                if let Some(sound) = screen.close_sound.take() {
                    super::sound_device::ask(sound);
                }
            }
        }
        return;
    }
    // "Release this POKéMON?": up and down choose YES or NO, A answers, B is NO.
    if let Some(yes) = screen.release {
        if pressed(&[KeyCode::ArrowUp, KeyCode::KeyW, KeyCode::ArrowDown, KeyCode::KeyS]) {
            screen.release = Some(!yes);
        } else if back {
            screen.release = None;
        } else if choose {
            screen.release = None;
            if yes {
                let Session { data, state, .. } = &mut *session;
                release_here(screen, data, state);
            }
        }
        return;
    }
    // ITEM's small menu: up and down choose, A answers, B goes back to the action list (on ITEM).
    if let Some(sel) = screen.item_menu {
        let at = item_at(screen.box_id, screen.cursor);
        let words = item_words(&session.data, &session.state, at);
        if words.is_empty() {
            // The menu opens only for a Pokémon that is not an EGG (`item_words`): one open with no words is a broken rule.
            screen.item_menu = None;
            session.error = format!("The boxes' ITEM menu was open at {at:?} with no words: it opens only for a Pokémon that is not an EGG.");
            return;
        }
        let n = words.len();
        if pressed(&[KeyCode::ArrowUp, KeyCode::KeyW]) {
            screen.item_menu = Some((sel + n - 1) % n);
        } else if pressed(&[KeyCode::ArrowDown, KeyCode::KeyS]) {
            screen.item_menu = Some((sel + 1) % n);
        } else if back {
            screen.item_menu = None;
        } else if choose {
            screen.item_menu = None;
            match words.get(sel).copied() {
                Some("GIVE") => {
                    screen.actions = None;
                    screen.want_bag = Some(at);
                }
                Some("TAKE") => {
                    screen.actions = None;
                    let Session { data, state, error, .. } = &mut *session;
                    if let Err(e) = take_item(screen, data, state, at) {
                        *error = e;
                    }
                }
                Some("INFO") => {
                    screen.actions = None;
                    let Session { data, state, error, .. } = &mut *session;
                    if let Err(e) = item_info(screen, data, state, at) {
                        *error = e;
                    }
                }
                Some("CANCEL") => {}
                other => session.error = format!("The boxes' ITEM menu answered {other:?} at {at:?}: its words are {words:?}."),
            }
        }
        return;
    }
    if let Some(sel) = screen.actions {
        let n = actions(screen.cursor).len();
        if pressed(&[KeyCode::ArrowUp, KeyCode::KeyW]) {
            screen.actions = Some((sel + n - 1) % n);
        } else if pressed(&[KeyCode::ArrowDown, KeyCode::KeyS]) {
            screen.actions = Some((sel + 1) % n);
        } else if back {
            screen.actions = None;
        } else if choose {
            let Session { data, state, .. } = &mut *session;
            if let Err(e) = press_a(screen, data, state) {
                session.error = e;
            }
            open_summary(screen, &mut session, team.as_deref_mut());
        }
        return;
    }
    for (keys_for, d) in [
        ([KeyCode::ArrowUp, KeyCode::KeyW], Dir::Up),
        ([KeyCode::ArrowDown, KeyCode::KeyS], Dir::Down),
        ([KeyCode::ArrowLeft, KeyCode::KeyA], Dir::Left),
        ([KeyCode::ArrowRight, KeyCode::KeyD], Dir::Right),
    ] {
        if pressed(&keys_for) {
            screen.cursor = step(screen.cursor, d);
        }
    }
    if pressed(&[KeyCode::KeyQ]) {
        screen.box_id = (screen.box_id + TOTAL_BOXES_COUNT - 1) % TOTAL_BOXES_COUNT;
    }
    if pressed(&[KeyCode::KeyE]) {
        screen.box_id = (screen.box_id + 1) % TOTAL_BOXES_COUNT;
    }
    if back {
        if screen.held.is_some() {
            screen.held = None;
        } else {
            if !screen.choosing {
                // Task_OnBPressed (pokemon_storage_system_tasks.c 2025): leaving the storage.
                super::sound_device::ask("pc.off");
            }
            screen.open = false;
            screen.just_closed = true;
        }
        return;
    }
    if choose && screen.choosing {
        let state = &session.state;
        screen.picked = match screen.cursor {
            Place::Party(i) if i < state.party.len() => Some(Pick::Party(i)),
            Place::Box(k) if state.storage.boxes[screen.box_id][k].is_some() => Some(Pick::Box(screen.box_id, k)),
            _ => None,
        };
        if screen.picked.is_some() {
            screen.open = false;
            screen.just_closed = true;
        } else {
            super::sound_device::ask("menu.refuse");
        }
        return;
    }
    if choose {
        let Session { data, state, .. } = &mut *session;
        if let Err(e) = press_a(screen, data, state) {
            session.error = e;
        }
    }
}

/// SUMMARY was chosen (`press_a` left the word): the POKéMON screen's Summary opens on the Pokémon at the cursor.
pub(super) fn open_summary(screen: &mut BoxesScreen, session: &mut Session, team: Option<&mut super::team_screen::Team>) {
    if !std::mem::take(&mut screen.want_summary) {
        return;
    }
    let Some(team) = team else { return };
    let Session { data, state, .. } = &mut *session;
    let lent = lend(screen, data, state);
    match lent {
        Ok((view, at)) => {
            session.party_lent = view.stash.is_some();
            let mut view = view;
            view.team_was = team.open.then_some(team.cursor);
            team.open_at(false);
            team.boxed = true;
            team.cursor = at;
            team.move_cursor = 0;
            team.mode = super::team_screen::Mode::Summary(0);
            screen.view = Some(view);
        }
        Err(e) => session.error = e,
    }
}

/// A (or ENTER) with no line showing: the one path for choosing an action, putting down, or opening the
/// action list. The keyboard and the gamepad both reach it through the same keys.
fn press_a(screen: &mut BoxesScreen, data: &Data, state: &mut State) -> Result<(), String> {
    if let Some(sel) = screen.actions.take() {
        let (box_id, at) = (screen.box_id, screen.cursor);
        // STORE and WITHDRAW: what the quest log is told of them, read before anything moves
        let told = (sel == STORE)
            .then(|| species_at(state, box_id, at))
            .flatten()
            .and_then(|moved| {
                let (from, to) = match at {
                    Place::Party(_) => (None, Some(box_id as u8)),
                    Place::Box(_) => (Some(box_id as u8), None),
                };
                firered_native_prototype::quest_log_uses::box_event(from, to, moved, None)
            });
        let result = match (sel, at) {
            (MOVE, _) => {
                screen.held = Some((box_id, at));
                Ok(None)
            }
            (SUMMARY, _) => {
                screen.want_summary = true;
                Ok(None)
            }
            // ITEM opens its small menu over the list with SE_SELECT (Task_OnSelectedMon state 0, pokemon_storage_system_tasks.c 941); an
            // EGG has none: A does nothing and the list stays on ITEM, with no sound (SetSelectionMenuTexts FALSE, pokemon_storage_system_data.c
            // 1252).
            (ITEM, at) => {
                screen.actions = Some(ITEM);
                if !item_words(data, state, item_at(box_id, at)).is_empty() {
                    super::sound_device::ask("menu.confirm");
                    screen.item_menu = Some(0);
                }
                Ok(None)
            }
            (STORE, Place::Party(i)) => state.deposit(data, i, box_id, screen.keep).map(Result::err),
            (STORE, Place::Box(k)) => state.withdraw(data, box_id, k, screen.keep).map(Result::err),
            // RELEASE asks first; the last Pokémon that can fight is refused before the question.
            (RELEASE, at) if state.release_refusal(data, release_at(box_id, at)).is_some() => Ok(state.release_refusal(data, release_at(box_id, at))),
            (RELEASE, _) => {
                screen.release = Some(false);
                Ok(None)
            }
            _ => Ok(None),
        };
        if let Some(r) = result? {
            super::sound_device::ask("menu.refuse");
            screen.line = Some(refusal_line(r).to_string());
        } else {
            state.quest_events.extend(told);
        }
        return Ok(());
    }
    if screen.held.is_some() {
        return put_down(screen, data, state);
    }
    let filled = match screen.cursor {
        Place::Party(i) => i < state.party.len(),
        Place::Box(k) => state.storage.boxes[screen.box_id][k].is_some(),
    };
    if filled {
        screen.actions = Some(0);
    }
    Ok(())
}

/// Draws the screen while it is open.
#[allow(clippy::too_many_arguments)]
pub(super) fn draw(
    mut c: Commands,
    mut screen: ResMut<BoxesScreen>,
    session: Res<Session>,
    pad: Res<super::gamepad::Pad>,
    (portraits, kept): (Res<super::portraits::Portraits>, Res<super::portraits::BoxPortraits>),
    (fonts, icons, server): (Option<Res<Fonts>>, Option<Res<Icons>>, Res<AssetServer>),
) {
    let screen = &mut *screen;
    // While the Summary is up over the boxes the boxes are not drawn (the POKéMON screen is).
    if !screen.open || screen.view.is_some() {
        if let Some(root) = screen.root.take() {
            c.entity(root).despawn();
        }
        screen.drawn = None;
        return;
    }
    let (Some(fonts), Some(icons)) = (fonts, icons) else { return };
    let data = &session.data;
    let st = &session.state;
    let name_of = |m: &firered_native_prototype::core::Pokemon| super::battle_screen::party_name_of(data, m);
    let boxed_name = |b: &firered_native_prototype::core::BoxPokemon| boxed_name(data, b);
    let shown_box = &st.storage.boxes[screen.box_id];
    let pad_ui = pad.shows_pad();
    let p = |g: &str, a: &str| (g.to_string(), a.to_string());
    let (lb, rb) = if pad_ui { (pad.name(Gb::LeftTrigger), pad.name(Gb::RightTrigger)) } else { ("Q", "E") };
    let prompts = if pad_ui {
        vec![p(pad.name(Gb::South), if screen.held.is_some() { "PUT DOWN" } else { "CHOOSE" }), p(&format!("{lb} / {rb}"), "BOX"), p(pad.name(Gb::East), "BACK")]
    } else {
        vec![p(super::prompt_keys::OK, if screen.held.is_some() { "PUT DOWN" } else { "CHOOSE" }), p("Q / E", "BOX"), p(super::prompt_keys::BACK, "BACK")]
    };
    let shown = Shown {
        box_name: st.storage.name(screen.box_id).to_string(),
        count: shown_box.iter().filter(|s| s.is_some()).count(),
        party: st.party.iter().map(name_of).collect(),
        slots: shown_box.iter().map(|s| s.as_ref().map(boxed_name)).collect(),
        cursor: Some(screen.cursor),
        held: screen.held,
        actions: match screen.item_menu {
            Some(sel) => Some((item_words(data, st, item_at(screen.box_id, screen.cursor)).iter().map(|s| s.to_string()).collect(), sel)),
            None => screen.actions.map(|sel| (actions(screen.cursor).iter().map(|s| s.to_string()).collect(), sel)),
        },
        line: screen.line.clone().unwrap_or_default(),
        release: screen.release,
        prompts,
    };
    let state = format!("{shown:?} {} {}", portraits.done, kept.generation);
    if screen.drawn.as_ref() == Some(&state) {
        return;
    }
    if let Some(root) = screen.root.take() {
        c.entity(root).despawn();
    }
    screen.drawn = Some(state);
    let kit = Kit { fonts: &fonts, icons: &icons, mock: false };
    let accent = Accent::Violet;
    let held_at = |place: Place| screen.held.is_some_and(|(b, at)| at == place && (matches!(place, Place::Party(_)) || b == screen.box_id));
    let root = c
        .spawn((
            Node { position_type: PositionType::Absolute, width: percent(100.), height: percent(100.), flex_direction: FlexDirection::Column, ..default() },
            GlobalZIndex(t::MENU_Z + 1),
        ))
        .with_children(|root| {
            parts::screen_backdrop(root);
            parts::header(root, &kit, accent, Icon::Pokemon, "BOXES", |r| {
                parts::tabs(r, &kit, accent, &[shown.box_name.as_str()], 0, lb, rb);
                r.spawn(kit.text(t::CHIP, format!("{}/{}", shown.count, IN_BOX_COUNT), accent.text()));
            });
            root.spawn(Node {
                flex_grow: 1.,
                padding: UiRect::new(px(t::MARGIN), px(t::MARGIN), px(t::SCREEN_TOP_GAP), px(t::SCREEN_BOTTOM_GAP)),
                column_gap: px(t::SCREEN_COLUMN_GAP),
                ..default()
            })
            .with_children(|body| {
                body.spawn(Node { flex_direction: FlexDirection::Column, row_gap: px(t::GAP_CARDS), flex_shrink: 0., ..default() }).with_children(|col| {
                    for (i, m) in st.party.iter().enumerate() {
                        let info = CardInfo {
                            name: name_of(m),
                            level: m.level,
                            hp: m.hp,
                            max_hp: m.stats[0],
                            gender: super::start_menu::gender(data, m),
                            status: firered_native_prototype::pokerus::ailment(m.hp, m.status, m.pokerus),
                            portrait: Some({
                                let key = if m.is_egg { "egg".to_string() } else { super::models::pokemon_key(data, m) };
                                // The picture follows the Pokemon: the team's, else the boxes' kept one of its kind, else the 2D one.
                                match portraits.picture_of(&server, i, &key) {
                                    p @ super::ui_parts::Portrait::Model(_) => p,
                                    p => kept.model(&key).unwrap_or(p),
                                }
                            }),
                            tag: None,
                            held: firered_native_prototype::held_items::mark(data, m.held_item),
                        };
                        let info = if m.is_egg { super::ui_parts::egg_card(info, portraits.egg_icon()) } else { info };
                        let here = screen.cursor == Place::Party(i);
                        let state = if held_at(Place::Party(i)) {
                            CardState::PickedUp
                        } else if here {
                            if m.hp == 0 && !m.is_egg { CardState::FaintedSelected } else { CardState::Selected }
                        } else if m.hp == 0 && !m.is_egg {
                            CardState::Fainted
                        } else {
                            CardState::Normal
                        };
                        parts::card(col, &kit, &info, state, accent);
                    }
                    if let Place::Party(i) = screen.cursor {
                        if i >= st.party.len() {
                            col.spawn(kit.text(t::BODY, "An empty place in the party.", t::INK_SOFT));
                        }
                    }
                });
                // The grid on the left of its panel; the highlighted Pokemon's name and its actions beside it,
                // so every action stays above the help line (the release review).
                parts::panel(
                    body,
                    Node { flex_grow: 1., padding: UiRect::all(px(t::PANEL_PAD)), column_gap: px(t::PANEL_PAD), ..default() },
                    |panel| {
                        panel.spawn(Node { flex_direction: FlexDirection::Column, row_gap: px(t::BOX_GAP), flex_shrink: 0., ..default() }).with_children(|grid| {
                            for row in 0..ROWS {
                                grid.spawn(Node { column_gap: px(t::BOX_GAP), ..default() }).with_children(|r| {
                                    for col in 0..COLS {
                                        let k = row * COLS + col;
                                        // The model's picture, kept per kind (D-568); FireRed's 2D one for an egg and for a kind with no model.
                                        let picture = shown_box[k].as_ref().map(|b| {
                                            let key = if b.is_egg { "egg".to_string() } else { super::models::box_pokemon_key(data, b) };
                                            kept.model(&key).unwrap_or_else(|| portraits.of_kind(&server, &key))
                                        });
                                        parts::box_slot(r, &kit, picture, screen.cursor == Place::Box(k), held_at(Place::Box(k)), accent);
                                    }
                                });
                            }
                        });
                        let about = match screen.cursor {
                            Place::Box(k) => shown_box[k].as_ref().map(|b| boxed_name(b)),
                            Place::Party(i) => st.party.get(i).map(name_of),
                        };
                        panel.spawn(Node { flex_direction: FlexDirection::Column, row_gap: px(t::BOX_GAP), flex_grow: 1., min_width: px(0.), ..default() }).with_children(|side| {
                            side.spawn(kit.text(t::ROW_NAME, about.unwrap_or_default(), t::INK));
                            if let Some(yes) = shown.release {
                                side.spawn(Node { width: percent(100.), max_width: px(t::BOX_ACTIONS_W), flex_direction: FlexDirection::Column, row_gap: px(t::GAP_PANEL_BUTTONS), ..default() }).with_children(|b| {
                                    parts::panel_button(b, &kit, "YES", yes, accent);
                                    parts::panel_button(b, &kit, "NO", !yes, accent);
                                });
                            } else if let Some((labels, sel)) = &shown.actions {
                                side.spawn(Node { width: percent(100.), max_width: px(t::BOX_ACTIONS_W), flex_direction: FlexDirection::Column, row_gap: px(t::GAP_PANEL_BUTTONS), ..default() }).with_children(|b| {
                                    for (i, l) in labels.iter().enumerate() {
                                        parts::panel_button(b, &kit, l, i == *sel, accent);
                                    }
                                });
                            }
                        });
                    },
                );
            });
            let help = if !shown.line.is_empty() {
                shown.line.clone()
            } else if shown.release.is_some() {
                RELEASE_ASK.to_string()
            } else {
                "Move POKéMON between your party and the BOXES.".to_string()
            };
            parts::help_line(root, &kit, &help);
            let pr: Vec<(&str, &str)> = shown.prompts.iter().map(|(g, a)| (g.as_str(), a.as_str())).collect();
            parts::prompt_bar(root, &kit, &pr);
        })
        .id();
    screen.root = Some(root);
    screen.shown = shown;
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// BOXES FROM THE MENU (N-4, the rules' row): the BOXES key on the POKeMON screen opens the boxes under Modern's rule and does nothing under FireRed
    /// original's (`team_screen::boxes_key_opens` is the gate the screen asks with the row's own value), and the boxes the PC opens keep a Pokemon's
    /// condition under Modern's and heal as FireRed's PC does under FireRed original's.
    pub(crate) fn the_boxes_open_from_the_menu_only_under_the_boxes_from_the_menu_row() {
        use super::super::team_screen::{boxes_key_opens, Mode};
        use firered_native_prototype::core::Rules;
        for (rules, opens) in [(Rules::modern(), true), (Rules::firered(), false)] {
            assert_eq!(boxes_key_opens(&Mode::List, None, true, rules.boxes_from_menu), opens, "{rules:?}");
            let mut screen = BoxesScreen::default();
            screen.open_keeping(rules.boxes_from_menu);
            assert!(screen.open && screen.keep == opens, "{rules:?}");
        }
    }

    /// The navigation table: every edge of the party and the grid.
    #[test]
    fn the_cursor_moves_through_party_and_grid_as_one_field() {
        use Dir::*;
        assert_eq!(step(Place::Party(0), Up), Place::Party(5));
        assert_eq!(step(Place::Party(5), Down), Place::Party(0));
        assert_eq!(step(Place::Party(2), Right), Place::Box(12));
        assert_eq!(step(Place::Party(5), Right), Place::Box(24));
        assert_eq!(step(Place::Party(3), Left), Place::Party(3));
        assert_eq!(step(Place::Box(12), Left), Place::Party(2));
        assert_eq!(step(Place::Box(13), Left), Place::Box(12));
        assert_eq!(step(Place::Box(5), Right), Place::Box(5));
        assert_eq!(step(Place::Box(2), Up), Place::Box(26));
        assert_eq!(step(Place::Box(27), Down), Place::Box(3));
        assert_eq!(refusal_line(BoxRefusal::LastFighter), "That's your last POKéMON!");
        assert_eq!(refusal_line(BoxRefusal::MailStore), "MAIL can't be stored!");
    }
    /// Every way a Pokemon moves through the PC is queued for the quest log (BUG-60070986).
    #[test]
    fn what_the_pc_does_with_a_pokemon_is_queued_for_the_quest_log() {
        use firered_native_prototype::core::{OtId, Pokemon};
        use firered_native_prototype::quest_log::ev;
        let data = Data::source();
        let mut st = State::new(&data, 3, 1);
        for _ in 0..3 {
            let m = Pokemon::create(&data, &mut st.rng, data.ids["SPECIES_PIDGEY"], 5, 31, None, OtId::Player, st.trainer_id).unwrap();
            st.party.push(m);
        }
        let mut s = BoxesScreen::default();
        s.open_keeping(true);
        // DEPOSIT from the card's list, then MOVE it to another place of the same box
        s.cursor = Place::Party(2);
        s.actions = Some(STORE);
        press_a(&mut s, &data, &mut st).unwrap();
        let at = st.storage.boxes[s.box_id].iter().position(Option::is_some).unwrap();
        (s.cursor, s.line) = (Place::Box(at), None);
        s.actions = Some(MOVE);
        press_a(&mut s, &data, &mut st).unwrap();
        s.cursor = Place::Box(at + 3);
        press_a(&mut s, &data, &mut st).unwrap();
        // MOVE it onto a party member: the two change places
        s.actions = Some(MOVE);
        press_a(&mut s, &data, &mut st).unwrap();
        s.cursor = Place::Party(1);
        press_a(&mut s, &data, &mut st).unwrap();
        let ids: Vec<u16> = st.quest_events.iter().map(|(id, _)| *id).collect();
        assert_eq!(ids, [ev::DEPOSITED_MON_PC, ev::MOVED_MON_WITHIN_BOX, ev::SWITCHED_PARTY_MON_FOR_PC_MON]);
    }

    fn total(st: &State) -> usize {
        st.party.len() + st.storage.boxes.iter().flatten().flatten().count()
    }

    /// The owner's loss (0.17.1): MOVE, then A on the same place deleted the Pokemon. Walks the keys the
    /// player presses (A opens the list, A picks MOVE, A puts down) and checks that the count of Pokemon,
    /// party plus every box, never changes, whatever is done while one is held.
    #[test]
    fn nothing_the_player_does_in_the_boxes_loses_a_pokemon() {
        use firered_native_prototype::core::{OtId, Pokemon};
        let data = Data::source();
        let mut st = State::new(&data, 3, 1);
        for _ in 0..3 {
            let m = Pokemon::create(&data, &mut st.rng, data.ids["SPECIES_PIDGEY"], 5, 31, None, OtId::Player, st.trainer_id).unwrap();
            st.party.push(m);
        }
        for (b, k) in [(0, 3), (0, 4), (2, 0)] {
            let m = st.party[0].clone();
            st.storage.boxes[b][k] = Some(m.into());
        }
        let count = total(&st);
        let mut s = BoxesScreen::default();
        s.open_keeping(true);
        let a = |s: &mut BoxesScreen, st: &mut State| {
            press_a(s, &data, st).unwrap();
            assert_eq!(total(st), count);
            s.line = None;
        };
        let pick_up = |s: &mut BoxesScreen, st: &mut State, at: Place| {
            s.cursor = at;
            a(s, st); // the list
            a(s, st); // MOVE
            assert!(s.held.is_some());
        };

        // MOVE, then A on the very same place (same box): it stays.
        pick_up(&mut s, &mut st, Place::Box(3));
        a(&mut s, &mut st);
        assert!(s.held.is_none() && st.storage.boxes[0][3].is_some(), "the same place keeps it");
        // Same for a party place.
        let first = st.party[0].personality;
        pick_up(&mut s, &mut st, Place::Party(0));
        a(&mut s, &mut st);
        assert_eq!(st.party[0].personality, first);
        // Onto an empty place, onto an occupied one (a swap), and back.
        pick_up(&mut s, &mut st, Place::Box(3));
        s.cursor = Place::Box(9);
        a(&mut s, &mut st);
        assert!(st.storage.boxes[0][3].is_none() && st.storage.boxes[0][9].is_some());
        pick_up(&mut s, &mut st, Place::Box(9));
        s.cursor = Place::Box(4);
        a(&mut s, &mut st);
        assert!(st.storage.boxes[0][9].is_some() && st.storage.boxes[0][4].is_some());
        // Hold, change box with LB / RB, put down in the other box (empty place, then a swap).
        pick_up(&mut s, &mut st, Place::Box(4));
        s.box_id = 1;
        s.cursor = Place::Box(0);
        a(&mut s, &mut st);
        assert!(st.storage.boxes[1][0].is_some());
        pick_up(&mut s, &mut st, Place::Box(0));
        s.box_id = 2;
        s.cursor = Place::Box(0);
        a(&mut s, &mut st);
        assert!(st.storage.boxes[1][0].is_some() && st.storage.boxes[2][0].is_some());
        // Hold one in box 1, change box, put it back on the same number in box 2 after coming round: same place only
        // when box and slot both match.
        pick_up(&mut s, &mut st, Place::Box(0));
        s.box_id = 1;
        a(&mut s, &mut st);
        assert!(st.storage.boxes[1][0].is_some());
        // A party one held, put on a party place past the end, and on a box place in another box.
        s.box_id = 0;
        pick_up(&mut s, &mut st, Place::Party(1));
        s.cursor = Place::Party(5);
        a(&mut s, &mut st);
        pick_up(&mut s, &mut st, Place::Party(1));
        s.box_id = 3;
        s.cursor = Place::Box(7);
        a(&mut s, &mut st);
        assert!(st.storage.boxes[3][7].is_some());
        // A boxed one held and put on a party place past the end: it is withdrawn; onto a filled one: swapped.
        pick_up(&mut s, &mut st, Place::Box(7));
        s.cursor = Place::Party(5);
        a(&mut s, &mut st);
        s.box_id = 1;
        pick_up(&mut s, &mut st, Place::Box(0));
        s.cursor = Place::Party(0);
        a(&mut s, &mut st);
        // A refusal (the last fighter) loses nothing.
        for m in st.party.iter_mut().skip(1) {
            m.hp = 0;
        }
        pick_up(&mut s, &mut st, Place::Party(0));
        s.box_id = 0;
        s.cursor = Place::Box(20);
        a(&mut s, &mut st);
        // B while holding and the screen closing and reopening while holding drop nothing.
        pick_up(&mut s, &mut st, Place::Party(0));
        s.held = None; // B
        pick_up(&mut s, &mut st, Place::Party(0));
        s.open = false;
        s.open_keeping(true);
        assert!(s.held.is_none());
        assert_eq!(total(&st), count);
    }

    /// The owner's find (0.17.2): "I still can't see pkmn summary from pc". Through the keys: A on a boxed Pokémon opens its list, SUMMARY
    /// shows that Pokémon, down shows the next boxed one, B comes back with the cursor on it, and RELEASE asks first, takes it after YES
    /// with FireRed's two lines, and refuses the last Pokémon that can fight. The Summary's own keys are the POKéMON screen's `Team::press`.
    #[test]
    fn summary_steps_through_the_box_and_release_asks_first() {
        use super::super::team_screen::{Press, Team};
        use firered_native_prototype::{core::OtId, Game};
        let world = firered_native_prototype::World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        let mut game = Game::new(&world, "viridian_center");
        let mut session = Session::open(Default::default(), false, &mut game, &world);
        let data = Data::source();
        for name in ["SPECIES_PIDGEY", "SPECIES_RATTATA"] {
            let m = Pokemon::create(&data, &mut session.state.rng, data.ids[name], 5, 31, None, OtId::Player, session.state.trainer_id).unwrap();
            session.state.party.push(m);
        }
        for (slot, name) in [(3, "SPECIES_PIDGEY"), (4, "SPECIES_RATTATA"), (9, "SPECIES_CATERPIE")] {
            let m = Pokemon::create(&data, &mut session.state.rng, data.ids[name], 7, 31, None, OtId::Player, session.state.trainer_id).unwrap();
            session.state.storage.boxes[0][slot] = Some(m.into());
        }
        let boxed: Vec<u16> = [3, 4, 9].iter().map(|&k| session.state.storage.boxes[0][k].as_ref().unwrap().species).collect();
        let party_before: Vec<u16> = session.state.party.iter().map(|m| m.species).collect();
        let mut app = App::new();
        app.insert_resource(session).init_resource::<Team>().init_resource::<BoxesScreen>().insert_resource(ButtonInput::<KeyCode>::default());
        // The Summary's keys, as team_screen::controls hands them to Team::press.
        fn summary_keys(mut team: ResMut<Team>, keys: Res<ButtonInput<KeyCode>>, session: Res<Session>) {
            if !team.open {
                return;
            }
            for (key, press) in [(KeyCode::ArrowDown, Press::Down), (KeyCode::ArrowUp, Press::Up), (KeyCode::ShiftLeft, Press::Back)] {
                if keys.just_pressed(key) {
                    team.press(press, session.state.party.len(), "");
                    break;
                }
            }
        }
        app.add_systems(Update, (controls, summary_keys).chain());
        fn key(app: &mut App, k: Option<KeyCode>) {
            let mut input = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
            input.reset_all();
            if let Some(k) = k {
                input.press(k);
            }
            app.update();
        }
        let screen = |app: &App| app.world().resource::<BoxesScreen>().cursor;
        app.world_mut().resource_mut::<BoxesScreen>().open_keeping(true);
        app.world_mut().resource_mut::<BoxesScreen>().cursor = Place::Box(3);
        // A, down to SUMMARY, A.
        key(&mut app, Some(KeyCode::Space));
        key(&mut app, Some(KeyCode::ArrowDown));
        assert_eq!(app.world().resource::<BoxesScreen>().actions, Some(1), "the list's second word is SUMMARY");
        key(&mut app, Some(KeyCode::Space));
        let shows = |app: &App| {
            let team = app.world().resource::<Team>();
            (team.open, team.cursor, app.world().resource::<Session>().state.party.get(team.cursor).map(|m| m.species))
        };
        assert_eq!(shows(&app), (true, 0, Some(boxed[0])), "SUMMARY shows the Pokémon A was pressed on");
        assert_eq!(app.world().resource::<Session>().state.party.len(), 3, "the box's three stand in the Summary's list");
        assert!(app.world().resource::<Session>().party_lent, "nothing is written while the party is lent");
        // Down: the next boxed one, then the one after.
        key(&mut app, Some(KeyCode::ArrowDown));
        assert_eq!(shows(&app), (true, 1, Some(boxed[1])), "down shows the next boxed Pokémon");
        key(&mut app, Some(KeyCode::ArrowDown));
        assert_eq!(shows(&app).2, Some(boxed[2]));
        // B closes the Summary; the next frame has the party back and the cursor on the last Pokémon shown.
        key(&mut app, Some(KeyCode::ShiftLeft));
        key(&mut app, None);
        let session = app.world().resource::<Session>();
        assert_eq!(session.state.party.iter().map(|m| m.species).collect::<Vec<_>>(), party_before, "the party is back as it was");
        assert!(!session.party_lent && screen(&app) == Place::Box(9) && !app.world().resource::<BoxesScreen>().viewing());
        // RELEASE (the fifth word) asks, NO is the first answer, YES takes it with FireRed's two lines.
        key(&mut app, Some(KeyCode::Space));
        for _ in 0..4 {
            key(&mut app, Some(KeyCode::ArrowDown));
        }
        key(&mut app, Some(KeyCode::Space));
        assert_eq!(app.world().resource::<BoxesScreen>().release, Some(false), "RELEASE asks, NO first");
        key(&mut app, Some(KeyCode::Space));
        assert!(app.world().resource::<Session>().state.storage.boxes[0][9].is_some(), "NO keeps it");
        key(&mut app, Some(KeyCode::Space));
        for _ in 0..4 {
            key(&mut app, Some(KeyCode::ArrowDown));
        }
        key(&mut app, Some(KeyCode::Space));
        key(&mut app, Some(KeyCode::ArrowDown));
        key(&mut app, Some(KeyCode::Space));
        assert!(app.world().resource::<Session>().state.storage.boxes[0][9].is_none(), "YES releases it");
        let name = super::super::team_screen::species_name(&app.world().resource::<Session>().data, boxed[2]);
        assert_eq!(app.world().resource::<BoxesScreen>().line.as_deref(), Some(released_line(&name).as_str()));
        key(&mut app, Some(KeyCode::Space));
        assert_eq!(app.world().resource::<BoxesScreen>().line.as_deref(), Some(bye_line(&name).as_str()));
        key(&mut app, Some(KeyCode::Space));
        assert!(app.world().resource::<BoxesScreen>().line.is_none());
        // The last Pokémon that can fight is refused before the question.
        {
            let mut session = app.world_mut().resource_mut::<Session>();
            session.state.party.truncate(1);
        }
        app.world_mut().resource_mut::<BoxesScreen>().cursor = Place::Party(0);
        key(&mut app, Some(KeyCode::Space));
        for _ in 0..4 {
            key(&mut app, Some(KeyCode::ArrowDown));
        }
        key(&mut app, Some(KeyCode::Space));
        assert_eq!(app.world().resource::<BoxesScreen>().line.as_deref(), Some("That's your last POKéMON!"));
        assert_eq!(app.world().resource::<Session>().state.party.len(), 1);
        assert!(app.world().resource::<BoxesScreen>().release.is_none());
    }

    /// The owner's ask (12-05): "a button for item give take as well". Through the keys and the screens' own systems in main.rs's order
    /// (menu_sounds, hand_back, menu_repeat, the PC, the boxes, the POKéMON screen, the BAG), the boxes opened as the owner opens them: X on the
    /// POKéMON screen. Every sound check is what the player hears (menu_sounds' SE_SELECTs and the screens' own sounds, by FireRed's names).
    /// The POKéMON screen under the boxes never reads a key meant for the boxes or their BAG (FireRed has no screen under the BAG here:
    /// GoToBagMenu ITEMMENULOCATION_PCBOX): after every GIVE, and after B in the BAG, it is open on its list, on the same card.
    /// - A on a boxed Pokémon, down to ITEM, A opens its small menu with SE_SELECT (Task_OnSelectedMon 941); B goes back with one SE_SELECT.
    /// - GIVE (A, no sound: GIVE2) opens the BAG on the ITEMS pocket; a key item there is refused with "The BICYCLE can't be held." and no
    ///   sound of its own, B leaves the line up silently and A closes it (Task_WaitAButtonAndCloseContextMenu); A on the POTION puts it on the
    ///   Pokémon with no line (GiveChosenBagItem). SELECT and X neither move nor sort in this BAG (item_menu.c 1059).
    /// - ITEM is then TAKE, INFO, CANCEL. INFO plays SE_WIN_OPEN alone at both ends; TAKE plays SE_SELECT alone with "Placed item in the BAG.",
    ///   or SE_FAILURE alone with "The BAG is full." when its stack is at 999; both lines close silently on the D-pad or B.
    /// - A MAIL holder gets INFO, CANCEL; on an EGG, A on ITEM does nothing and makes no sound; a party place does the same through the same
    ///   keys, and B in the BAG gives nothing. Every BAG count is exact.
    #[test]
    fn item_gives_and_takes_for_a_boxed_and_a_party_pokemon() {
        use super::super::bag_screen::{self, BagScreen, Mode as BagMode};
        use super::super::sound_device::{self, SoundPlayer};
        use firered_native_prototype::held_items::{self as hi, At};
        use firered_native_prototype::sound::{Request, song_name};
        use firered_native_prototype::sound_hooks::{Sound, lookup};
        use firered_native_prototype::{core::OtId, Game};
        let world = firered_native_prototype::World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        let mut game = Game::new(&world, "viridian_center");
        let mut session = Session::open(Default::default(), false, &mut game, &world);
        let data = Data::source();
        let (potion, mail, bicycle) = (data.ids["ITEM_POTION"], data.ids["ITEM_ORANGE_MAIL"], data.ids["ITEM_BICYCLE"]);
        let mut m = Pokemon::create(&data, &mut session.state.rng, data.ids["SPECIES_PIDGEY"], 7, 31, None, OtId::Player, session.state.trainer_id).unwrap();
        m.held_item = 0;
        session.state.storage.boxes[0][3] = Some(m.clone().into());
        session.state.party = vec![m.clone()];
        let mut egg: firered_native_prototype::core::BoxPokemon = m.clone().into();
        egg.is_egg = true;
        session.state.storage.boxes[0][4] = Some(egg);
        let mut mailer: firered_native_prototype::core::BoxPokemon = m.into();
        mailer.held_item = mail;
        session.state.storage.boxes[0][5] = Some(mailer);
        {
            let State { bag, events, .. } = &mut session.state;
            assert!(bag.add(&data, events, potion, 3));
            assert!(bag.add(&data, events, bicycle, 1));
        }
        assert_eq!(bag_screen::items(&session, 0), vec![(potion, 3)], "the ITEMS pocket holds 3 POTIONs and nothing else");
        assert_eq!(bag_screen::items(&session, 1), vec![(bicycle, 1)], "the KEY ITEMS pocket holds the BICYCLE and nothing else");
        let free = firered_native_prototype::free::Controller::new(&game);
        let mut app = App::new();
        app.insert_resource(super::super::Simulation {
            went_through: false,
            free,
            free_vector: [0.; 2],
            free_active: false,
            free_prev: None,
            world: world.clone(),
            game,
            displayed: Vec3::ZERO,
            blend: true,
            ticks: 0,
            accumulator: 0.,
            controls: firered_native_prototype::Input::default(),
            moving: false,
            dirty: false,
        })
        .insert_resource(session)
        .init_resource::<BoxesScreen>()
        .init_resource::<BagScreen>()
        .init_resource::<super::super::team_screen::Team>()
        .init_resource::<super::super::evolution_screen::Evolution>()
        .init_resource::<super::super::hand_back::HandBack>()
        .init_resource::<super::super::ride_field::RideAsk>()
        .init_resource::<super::super::escape_scene::EscapeScene>()
        .init_resource::<super::super::fishing_scene::FishingScene>()
        .init_resource::<super::super::itemfinder_scene::ItemfinderScene>()
        .init_resource::<super::super::vs_seeker_scene::VsSeekerScene>()
        .init_resource::<super::super::start_menu::StartMenu>()
        .init_resource::<super::super::fame_screen::FameScreen>()
        .init_resource::<super::super::trainer_card::TrainerCard>()
        .init_resource::<super::super::pokedex_screen::PokedexScreen>()
        .init_resource::<super::super::launcher::Launcher>()
        .init_resource::<super::super::gamepad::Pad>()
        .init_resource::<super::super::mail_card::MailCard>()
        .init_resource::<super::super::menu_repeat::MenuRepeat>()
        .insert_resource(Time::<bevy::time::Real>::default())
        .init_resource::<Time>()
        .insert_resource(super::super::shop_screen::ShopScreen::new(firered_native_prototype::shops::Shops::default()))
        .insert_resource(SoundPlayer::new(std::path::PathBuf::from("no-such-folder"), true))
        .insert_resource(super::super::roaming::Roamers::new(1))
        .insert_resource(super::super::field_screen::Field::new(0))
        .insert_resource(super::super::Preferences::load(Default::default()))
        .insert_resource(super::super::battle_screen::Screen::new(false))
        .init_resource::<super::super::battle_director::Director>()
        .add_message::<bevy::input::keyboard::KeyboardInput>()
        .insert_resource(ButtonInput::<KeyCode>::default());
        app.add_systems(
            Update,
            (super::super::menu_sounds::update, super::super::hand_back::new_frame, super::super::menu_repeat::repeat, pc, controls, super::super::team_screen::controls, bag_screen::controls).chain(),
        );
        // On this thread, so the sounds the screens ask for are this test's own (sound_device::take_asked_here).
        app.edit_schedule(Update, |s| {
            s.set_executor_kind(bevy::ecs::schedule::ExecutorKind::SingleThreaded);
        });
        fn key(app: &mut App, k: KeyCode) {
            let mut input = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
            input.reset_all();
            input.press(k);
            app.update();
        }
        // A frame with no key: menu_sounds hears the last key's move here (it compares what is selected, frame to frame).
        fn idle(app: &mut App) {
            app.world_mut().resource_mut::<ButtonInput<KeyCode>>().reset_all();
            app.update();
        }
        // What the player heard since the last call, by FireRed's names: menu_sounds' requests to the player, then the screens' own asks.
        fn heard(app: &mut App) -> Vec<&'static str> {
            let mut out: Vec<&'static str> = app
                .world_mut()
                .resource_mut::<SoundPlayer>()
                .sounds
                .take_requests()
                .into_iter()
                .map(|r| match r {
                    Request::Effect(n) => song_name(n).unwrap_or_else(|| panic!("effect {n} has no FireRed name")),
                    other => panic!("menu_sounds asked for {other:?}"),
                })
                .collect();
            out.extend(sound_device::take_asked_here().into_iter().map(|h| match lookup(h) {
                Some(Sound::Effect(name)) => name,
                other => panic!("{h} is {other:?}, not an effect"),
            }));
            out
        }
        // One key, then a quiet frame: exactly what that key made heard.
        fn press(app: &mut App, k: KeyCode) -> Vec<&'static str> {
            idle(app);
            heard(app);
            key(app, k);
            idle(app);
            heard(app)
        }
        let screen = |app: &App| {
            let s = app.world().resource::<BoxesScreen>();
            (s.actions, s.item_menu, s.want_bag, s.line.clone())
        };
        let potions = |app: &App| bag_screen::items(app.world().resource::<Session>(), 0);
        let held_box = |app: &App, k: usize| app.world().resource::<Session>().state.storage.boxes[0][k].as_ref().unwrap().held_item;
        let words = |app: &App, at: At| {
            let s = app.world().resource::<Session>();
            item_words(&s.data, &s.state, at)
        };
        let bag_state = |app: &App| {
            let b = app.world().resource::<BagScreen>();
            (b.open, b.pocket, b.pc_give)
        };
        // The POKéMON screen under the boxes: open, on its list, its card and nothing picked up.
        let team = |app: &App| {
            let t = app.world().resource::<super::super::team_screen::Team>();
            (t.open, t.mode.clone(), t.cursor, t.picked)
        };
        let team_list = (true, super::super::team_screen::Mode::List, 0, None);
        // A on the Pokémon (the list), down twice to ITEM, A: four SE_SELECTs (the list's A, two cursor moves, and the ITEM menu's opening).
        let open_item = |app: &mut App| {
            idle(app);
            heard(app);
            key(app, KeyCode::Space);
            key(app, KeyCode::ArrowDown);
            key(app, KeyCode::ArrowDown);
            key(app, KeyCode::Space);
            idle(app);
            heard(app)
        };
        let select4 = vec!["SE_SELECT"; 4];
        // GIVE through the BAG: the boxes step aside, the BAG opens on ITEMS for this Pokémon, and A on the POTION gives it without a word.
        // `refuse_first`: the BICYCLE (KEY ITEMS) is tried first and refused.
        let give_potion = |app: &mut App, at: At, refuse_first: bool| {
            assert_eq!(open_item(app), select4, "A on ITEM opens its menu with one SE_SELECT");
            assert_eq!(screen(app), (Some(2), Some(0), None, None), "A on ITEM opens its menu over the list, on GIVE");
            assert_eq!(press(app, KeyCode::Space), Vec::<&str>::new(), "GIVE plays nothing (GIVE2, Task_GiveItemFromBag)");
            assert_eq!(bag_state(app), (true, 0, Some(at)), "GIVE opens the BAG on the ITEMS pocket to pick for this Pokémon");
            assert!(!app.world().resource::<BoxesScreen>().open, "the boxes step aside for the BAG");
            // SELECT (MOVE) and X (SORT) do nothing in this BAG: the list is as it was and nothing is lifted.
            let before = (bag_screen::items(app.world().resource::<Session>(), 0), app.world().resource::<Session>().state.bag.meta.sort[0]);
            key(app, super::super::team_screen::SELECT_KEY);
            key(app, KeyCode::KeyX);
            assert_eq!(app.world().resource::<BagScreen>().moving, None, "SELECT lifts nothing in the PC's BAG");
            assert_eq!((bag_screen::items(app.world().resource::<Session>(), 0), app.world().resource::<Session>().state.bag.meta.sort[0]), before, "X sorts nothing");
            assert_eq!(bag_state(app), (true, 0, Some(at)), "and the BAG is still picking");
            if refuse_first {
                // KEY ITEMS: the BICYCLE can't be held (Task_ItemContext_PcBoxGive, item_menu.c 1760-1764: Task_PrintItemCantBeHeld). The
                // line has no sound of its own (the list's A is SE_SELECT); B does nothing; A closes it with SE_SELECT and the pick goes on.
                key(app, KeyCode::ArrowRight);
                assert_eq!(bag_state(app), (true, 1, Some(at)), "right goes to KEY ITEMS");
                assert_eq!(press(app, KeyCode::Space), vec!["SE_SELECT"], "A on the BICYCLE: the list's SE_SELECT and nothing more");
                let refused = BagMode::Message("The BICYCLE can't be held.".to_string());
                assert_eq!(app.world().resource::<BagScreen>().mode, refused, "\"The BICYCLE can't be held.\"");
                assert_eq!(press(app, KeyCode::Backspace), Vec::<&str>::new(), "B on the refusal plays nothing");
                assert_eq!(app.world().resource::<BagScreen>().mode, refused, "and leaves it up");
                assert_eq!(press(app, KeyCode::Space), vec!["SE_SELECT"], "A closes the refusal with SE_SELECT");
                assert_eq!(app.world().resource::<BagScreen>().mode, BagMode::List, "the list is back");
                assert_eq!(bag_state(app), (true, 1, Some(at)), "and the BAG is still picking");
                assert_eq!(bag_screen::items(app.world().resource::<Session>(), 1), vec![(bicycle, 1)], "the BICYCLE stays in the BAG");
                key(app, KeyCode::ArrowLeft);
                assert_eq!(bag_state(app), (true, 0, Some(at)), "left goes back to ITEMS");
            }
            assert_eq!(press(app, KeyCode::Space), vec!["SE_SELECT"], "A on the POTION: the list's SE_SELECT, and GIVE says nothing");
            assert_eq!(bag_state(app), (false, 0, None), "A on the POTION closes the BAG");
            assert!(app.world().resource::<BoxesScreen>().open, "the boxes are back");
            assert_eq!(screen(app), (None, None, None, None), "GIVE says nothing (GiveChosenBagItem)");
            assert_eq!(app.world().resource::<Session>().error, "", "the give was not refused");
            assert_eq!(team(app), team_list, "the POKéMON screen under the boxes read none of the BAG's keys");
        };
        // The POKéMON screen from the start menu, then X: the boxes open over it (BL-3011), on the party's first place.
        app.world_mut().resource_mut::<super::super::team_screen::Team>().open_at(false);
        assert!(app.world().resource::<Session>().state.rules().boxes_from_menu);
        key(&mut app, KeyCode::KeyX);
        assert!(app.world().resource::<BoxesScreen>().open, "X on the POKéMON screen opens the boxes");
        assert_eq!(team(&app), team_list);
        app.world_mut().resource_mut::<BoxesScreen>().cursor = Place::Box(3);
        assert_eq!(actions(Place::Box(3))[2], "ITEM");
        assert_eq!(words(&app, At::Box(0, 3)), vec!["GIVE", "CANCEL"], "one holding nothing: GIVE, CANCEL");
        // Down and up in the menu: SE_SELECT for each move. B (either key) goes back to the list on ITEM with one SE_SELECT.
        assert_eq!(open_item(&mut app), select4);
        assert_eq!(press(&mut app, KeyCode::ArrowDown), vec!["SE_SELECT"], "a move in the ITEM menu plays SE_SELECT");
        assert_eq!(screen(&app), (Some(2), Some(1), None, None), "down to CANCEL");
        assert_eq!(press(&mut app, KeyCode::ArrowUp), vec!["SE_SELECT"]);
        assert_eq!(press(&mut app, KeyCode::Backspace), vec!["SE_SELECT"], "B plays one SE_SELECT (HandleMenuInput)");
        assert_eq!(screen(&app), (Some(2), None, None, None), "B goes back to the list, on ITEM");
        key(&mut app, KeyCode::ShiftLeft);
        assert_eq!(screen(&app), (None, None, None, None));
        assert_eq!(open_item(&mut app), select4);
        assert_eq!(press(&mut app, KeyCode::ShiftLeft), vec!["SE_SELECT"], "the pad's B plays the same one SE_SELECT");
        assert_eq!(screen(&app), (Some(2), None, None, None));
        key(&mut app, KeyCode::ShiftLeft);
        give_potion(&mut app, At::Box(0, 3), true);
        assert_eq!((held_box(&app, 3), potions(&app)), (potion, vec![(potion, 2)]), "the POTION is held, and the BAG went from 3 to 2");
        // Now it holds one: TAKE, INFO, CANCEL.
        assert_eq!(words(&app, At::Box(0, 3)), vec!["TAKE", "INFO", "CANCEL"], "one holding an item: TAKE, INFO, CANCEL");
        // INFO: SE_WIN_OPEN alone, the description; the D-pad closes it with SE_WIN_OPEN alone, and the cursor stays.
        assert_eq!(open_item(&mut app), select4);
        assert_eq!(press(&mut app, KeyCode::ArrowDown), vec!["SE_SELECT"]);
        assert_eq!(press(&mut app, KeyCode::Space), vec!["SE_WIN_OPEN"], "INFO opens with SE_WIN_OPEN alone (Task_ShowItemInfo)");
        let described = bag_screen::item_description(&data, potion, false);
        assert_eq!(screen(&app), (None, None, None, Some(described.clone())), "INFO says the POTION's description");
        assert_eq!(press(&mut app, KeyCode::ArrowDown), vec!["SE_WIN_OPEN"], "the D-pad closes INFO with SE_WIN_OPEN alone");
        assert_eq!(screen(&app), (None, None, None, None), "the D-pad closes INFO");
        assert_eq!(app.world().resource::<BoxesScreen>().cursor, Place::Box(3), "the closing press does not move the cursor");
        assert_eq!(held_box(&app, 3), potion, "INFO changes nothing");
        // TAKE: into the BAG with SE_SELECT alone and "Placed item in the BAG."; the D-pad closes it silently.
        assert_eq!(open_item(&mut app), select4);
        assert_eq!(press(&mut app, KeyCode::Space), vec!["SE_SELECT"], "TAKE plays SE_SELECT alone (Task_ItemToBag)");
        assert_eq!(screen(&app), (None, None, None, Some(hi::PLACED_IN_BAG_LINE.to_string())), "TAKE says the PC's line");
        assert_eq!((held_box(&app, 3), potions(&app)), (0, vec![(potion, 3)]), "the POTION is back in the BAG: 2 to 3");
        assert_eq!(press(&mut app, KeyCode::ArrowLeft), Vec::<&str>::new(), "the D-pad closes TAKE's line with no sound");
        assert_eq!(screen(&app), (None, None, None, None), "the D-pad closes TAKE's line");
        assert_eq!(app.world().resource::<BoxesScreen>().cursor, Place::Box(3));
        // The BAG full: the POTIONs at 999, TAKE plays SE_FAILURE alone, says "The BAG is full.", and the item stays held.
        give_potion(&mut app, At::Box(0, 3), false);
        {
            let mut session = app.world_mut().resource_mut::<Session>();
            let State { bag, events, .. } = &mut session.state;
            assert!(bag.add(&data, events, potion, 997));
        }
        assert_eq!(potions(&app), vec![(potion, 999)]);
        assert_eq!(open_item(&mut app), select4);
        assert_eq!(press(&mut app, KeyCode::Space), vec!["SE_FAILURE"], "TAKE with no room plays SE_FAILURE alone");
        assert_eq!(screen(&app), (None, None, None, Some(hi::PC_BAG_FULL_LINE.to_string())), "TAKE with no room says the PC's line");
        assert_eq!((held_box(&app, 3), potions(&app)), (potion, vec![(potion, 999)]), "the POTION stays held and the BAG is unchanged");
        assert_eq!(press(&mut app, KeyCode::Backspace), Vec::<&str>::new(), "B closes the line with no sound");
        assert_eq!(screen(&app), (None, None, None, None), "B closes the line");
        // A MAIL holder: INFO, CANCEL; INFO says the MAIL's description.
        assert_eq!(words(&app, At::Box(0, 5)), vec!["INFO", "CANCEL"], "a MAIL holder: INFO, CANCEL");
        app.world_mut().resource_mut::<BoxesScreen>().cursor = Place::Box(5);
        assert_eq!(open_item(&mut app), select4);
        assert_eq!(press(&mut app, KeyCode::Space), vec!["SE_WIN_OPEN"]);
        assert_eq!(screen(&app), (None, None, None, Some(bag_screen::item_description(&data, mail, false))), "INFO on the MAIL");
        assert_eq!(press(&mut app, KeyCode::Space), vec!["SE_WIN_OPEN"]);
        assert_eq!(screen(&app), (None, None, None, None));
        assert_eq!(held_box(&app, 5), mail);
        // An EGG has no item menu: A on ITEM does nothing and plays nothing (three SE_SELECTs: the list's A and two moves); the list stays on ITEM.
        app.world_mut().resource_mut::<BoxesScreen>().cursor = Place::Box(4);
        assert_eq!(words(&app, At::Box(0, 4)), Vec::<&str>::new());
        assert_eq!(open_item(&mut app), vec!["SE_SELECT"; 3], "A on ITEM for an EGG plays nothing");
        assert_eq!(screen(&app), (Some(2), None, None, None), "an EGG gets no item menu, and the list stays on ITEM");
        key(&mut app, KeyCode::ShiftLeft);
        assert_eq!(screen(&app), (None, None, None, None));
        // A party place goes through the same keys. B in the BAG first: back to the boxes, nothing given.
        app.world_mut().resource_mut::<BoxesScreen>().cursor = Place::Party(0);
        assert_eq!(open_item(&mut app), select4);
        key(&mut app, KeyCode::Space);
        assert_eq!(bag_state(&app), (true, 0, Some(At::Party(0))));
        key(&mut app, KeyCode::ShiftLeft);
        assert_eq!(bag_state(&app), (false, 0, None), "B closes the BAG");
        assert!(app.world().resource::<BoxesScreen>().open, "and the boxes are back");
        assert_eq!(team(&app), team_list, "B in the BAG did not reach the POKéMON screen under the boxes");
        assert_eq!(screen(&app), (None, None, None, None));
        assert_eq!((app.world().resource::<Session>().state.party[0].held_item, potions(&app)), (0, vec![(potion, 999)]), "B gives nothing");
        give_potion(&mut app, At::Party(0), false);
        assert_eq!((app.world().resource::<Session>().state.party[0].held_item, potions(&app)), (potion, vec![(potion, 998)]), "GIVE for a party place");
        assert_eq!(open_item(&mut app), select4);
        assert_eq!(press(&mut app, KeyCode::Space), vec!["SE_SELECT"]);
        assert_eq!(screen(&app), (None, None, None, Some(hi::PLACED_IN_BAG_LINE.to_string())));
        assert_eq!((app.world().resource::<Session>().state.party[0].held_item, potions(&app)), (0, vec![(potion, 999)]), "TAKE for a party place");
        // BUG-11adf03a: leaving the storage is heard (Task_OnBPressed, pokemon_storage_system_tasks.c 2025: SE_PC_OFF), alone; a trade's chooser is no PC.
        app.world_mut().resource_mut::<BoxesScreen>().open_from_menu();
        assert_eq!(press(&mut app, KeyCode::ShiftLeft), vec!["SE_PC_OFF"]);
        assert!(!app.world().resource::<BoxesScreen>().open);
        app.world_mut().resource_mut::<BoxesScreen>().open_for_choice();
        assert!(!press(&mut app, KeyCode::ShiftLeft).contains(&"SE_PC_OFF"));
    }
}

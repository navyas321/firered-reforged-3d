//! The start menu (BL-2977, menu look step L2; designs BL-2871 and BL-2961). Enter on the keyboard or
//! Menu on a controller opens it wherever you can walk; the world stands still while it is open. The
//! party is on the left (state only), FireRed's column on the right, FireRed's help sentence for the
//! highlighted entry, and a prompt bar for the device in use. An entry appears once it is earned and
//! once its screen exists: POKéMON (with a team) opens the Team screen, SAVE asks FireRed's question and
//! saves on YES, OPTION opens the settings, EXIT closes; POKéDEX, BAG and the Trainer Card join with their screens (L3 to L6). The
//! cursor stays where it was; the menu comes back after the Team screen or the settings close, as in
//! FireRed. X (T on the keyboard) still opens party order directly (D-40).
use super::ui_icons::{Icon, Icons};
use super::ui_parts::{self as parts, CardInfo, CardState, Kit};
use super::ui_tokens::{self as t, Accent, Fonts};
use super::{Preferences, Simulation, battle_screen, field_screen, models, persistence, portraits, team_screen};
use bevy::prelude::*;
use firered_native_prototype::list_move::{Dir, answer};

/// A start-menu entry, in FireRed's order (POKéDEX, BAG and the Trainer Card are shown from L3 to L6).
#[allow(dead_code)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Entry {
    /// The Safari Zone game's first entry (gText_MenuRetire): leave the game and go back to the registration counter.
    Retire,
    Pokedex,
    Pokemon,
    Bag,
    /// Modern only (owner D-1056): the Town Map, once it is held.
    TownMap,
    Player,
    Save,
    Option,
    /// The HELP SYSTEM (help_system.c; FireRed opens it on L, which this game turns the camera with): the help window over the field.
    Help,
    Exit,
}

impl Entry {
    pub fn label(self) -> &'static str {
        match self {
            Entry::Retire => "RETIRE",
            Entry::Pokedex => "POKéDEX",
            Entry::Pokemon => "POKéMON",
            Entry::Bag => "BAG",
            Entry::TownMap => "TOWN MAP",
            // The menu shows the save's own name (draw: State::player_name); this is the default's.
            Entry::Player => firered_native_prototype::core::DEFAULT_PLAYER_NAME,
            Entry::Save => "SAVE",
            Entry::Option => "OPTION",
            Entry::Help => "HELP",
            Entry::Exit => "EXIT",
        }
    }
    fn icon(self) -> (Icon, Accent) {
        match self {
            Entry::Retire => (Icon::Exit, Accent::Flame),
            Entry::Pokedex => (Icon::Pokedex, Accent::Leaf),
            Entry::Pokemon => (Icon::Pokemon, Accent::Flame),
            Entry::Bag => (Icon::Bag, Accent::Sky),
            Entry::TownMap => (Icon::KeyItem, Accent::Teal),
            Entry::Player => (Icon::Trainer, Accent::Gold),
            Entry::Save => (Icon::Save, Accent::Teal),
            Entry::Option => (Icon::Options, Accent::Slate),
            Entry::Help => (Icon::Place, Accent::Teal),
            Entry::Exit => (Icon::Exit, Accent::Flame),
        }
    }
    /// FireRed's help sentence for the entry (strings.c, gStartMenuDesc_*), on one line.
    pub fn help(self) -> &'static str {
        match self {
            // gStartMenuDesc_Retire (strings.c 906).
            Entry::Retire => "Retire from the SAFARI GAME and return to the registration counter.",
            Entry::Pokedex => "A device that records POKéMON secrets upon meeting or catching them.",
            Entry::Pokemon => "Check and organize POKéMON that are traveling with you in your party.",
            Entry::Bag => "Equipped with pockets for storing items you bought, received, or found.",
            Entry::TownMap => "Look at the map of KANTO. With FLY, choose a place you have been to and fly there.",
            Entry::Player => "Check your money and other game data.",
            Entry::Save => "Save your game with a complete record of your progress to take a break.",
            Entry::Option => "Adjust various game settings such as text speed, game rules, etc.",
            Entry::Help => "Look up how to play, topic by topic: what to do, how to do it, what a word means.",
            Entry::Exit => "Go to the title screen or quit the game.",
        }
    }
}

/// The entries shown: FireRed's order, each once it is earned (POKéDEX once the player has it, POKéMON
/// with a team).
impl StartMenu {
    /// What the menu has selected (the cursor, the save picked, the question's answer), for the cursor sound.
    pub fn selection(&self) -> String {
        format!("{}/{:?}/{:?}", self.cursor, self.picking, self.asking)
    }
    /// An item used from the BAG that goes back to the field (a rod, the ESCAPE ROPE): every menu is left, none comes back when
    /// the BAG closes (FireRed exits the whole menu to the field for these).
    pub(super) fn leave_for_field(&mut self) {
        self.open = false;
        self.back_to = None;
        self.just_changed = true;
    }
    /// The highlighted row (for the smokes).
    pub(super) fn highlighted(&self) -> usize {
        self.cursor
    }
}

pub(super) fn menu_entries(has_team: bool, has_dex: bool) -> Vec<Entry> {
    let mut v = if has_dex { vec![Entry::Pokedex] } else { Vec::new() };
    v.extend(entries(has_team));
    v
}

/// The entries the menu shows in the field: in the Safari Zone game FireRed's own list (SetUpStartMenu_SafariZone: RETIRE first, no
/// SAVE), else the ordinary one.
pub(super) fn menu_list(state: &firered_native_prototype::core::State, data: &firered_native_prototype::core::Data) -> Vec<Entry> {
    let (has_team, has_dex) = (!state.party.is_empty(), state.events.flag_get(super::pokedex_screen::POKEDEX_FLAG));
    if !state.events.flag_get(firered_native_prototype::safari::SAFARI_MODE_FLAG) {
        let mut v = menu_entries(has_team, has_dex);
        // Owner D-1056 (Modern): TOWN MAP follows the BAG once the Town Map is held.
        if state.rules().town_map_menu() && state.has_town_map(data) {
            let at = v.iter().position(|e| *e == Entry::Bag).map_or(v.len(), |i| i + 1);
            v.insert(at, Entry::TownMap);
        }
        return v;
    }
    let mut v = vec![Entry::Retire];
    if has_dex {
        v.push(Entry::Pokedex);
    }
    if has_team {
        v.push(Entry::Pokemon);
    }
    v.extend([Entry::Bag, Entry::Player, Entry::Option, Entry::Help, Entry::Exit]);
    v
}

/// The entries without the POKéDEX.
pub(super) fn entries(has_team: bool) -> Vec<Entry> {
    let mut v = Vec::new();
    if has_team {
        v.push(Entry::Pokemon);
    }
    v.extend([Entry::Bag, Entry::Player, Entry::Save, Entry::Option, Entry::Help, Entry::Exit]);
    v
}

/// One press on the open menu.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Press {
    Up,
    Down,
    /// A (Space or Enter).
    Choose,
    /// B (Esc, Backspace or Shift), or Menu again (Enter on the keyboard toggles through Choose).
    Back,
    /// X (T on the keyboard): party order.
    PartyOrder,
}

/// What a press asks for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Action {
    Stay,
    Close,
    Open(Entry),
}

/// The navigation table (BL-2871 test 1): the cursor after a press and what it asks for. Up and down
/// wrap around the column.
pub(super) fn press(entries: &[Entry], cursor: usize, p: Press) -> (usize, Action) {
    let n = entries.len().max(1);
    let cursor = cursor.min(n - 1);
    match p {
        Press::Up => ((cursor + n - 1) % n, Action::Stay),
        Press::Down => ((cursor + 1) % n, Action::Stay),
        Press::Choose => match entries.get(cursor) {
            None => (cursor, Action::Close),
            Some(e) => (cursor, Action::Open(*e)),
        },
        Press::Back => (cursor, Action::Close),
        Press::PartyOrder if entries.contains(&Entry::Pokemon) => (cursor, Action::Open(Entry::Pokemon)),
        Press::PartyOrder => (cursor, Action::Stay),
    }
}

/// EXIT's question (BL-3060, D-178) and its three answers, top to bottom.
pub(super) const LEAVE_QUESTION: &str = "Leave the game?";
pub(super) const LEAVE_CHOICES: [&str; 3] = ["TO THE TITLE SCREEN", "QUIT THE GAME", "CANCEL"];

/// An answer to EXIT's question.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Leave {
    Title,
    Quit,
    /// CANCEL or B: back to the menu.
    Stay,
}

/// One press on EXIT's question: the highlighted answer after it, and the answer given (A on the
/// highlighted one, B as CANCEL). Up and down wrap.
pub(super) fn leave_press(cursor: usize, p: Press) -> (usize, Option<Leave>) {
    let n = LEAVE_CHOICES.len();
    match p {
        Press::Up => ((cursor + n - 1) % n, None),
        Press::Down => ((cursor + 1) % n, None),
        Press::Choose => (cursor, Some([Leave::Title, Leave::Quit, Leave::Stay][cursor.min(n - 1)])),
        Press::Back => (cursor, Some(Leave::Stay)),
        Press::PartyOrder => (cursor, None),
    }
}

/// FireRed's question on SAVE (save.inc gText_WouldYouLikeToSaveTheGame).
pub(super) const SAVE_QUESTION: &str = "Would you like to save the game?";
/// FireRed's second question when a save exists (save.inc gText_AlreadySaveFile_WouldLikeToOverwrite).
pub(super) const OVERWRITE_QUESTION: &str = "There is already a saved file. Is it okay to overwrite it?";

/// A question SAVE's menu asks about the chosen save (V3-7), with that save's number.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum SaveAsk {
    /// This game's own save: FireRed's question, then its overwrite question (as before 0.7.4).
    Firered(usize),
    Overwrite(usize),
    /// V3-3: another game's save, with that game's facts.
    Other(usize, String),
    /// V3-10: a save that can't be read.
    Unreadable(usize),
    /// V3-14: a save made by a newer version.
    Newer(usize),
    /// A save of the new world, on the old maps.
    NeedsNewMaps(usize),
}

impl SaveAsk {
    pub fn question(&self) -> String {
        match self {
            SaveAsk::Firered(_) => SAVE_QUESTION.into(),
            SaveAsk::Overwrite(_) => OVERWRITE_QUESTION.into(),
            SaveAsk::Other(n, facts) => format!("SAVE {n} holds another game {facts}. Save over it? It cannot be brought back."),
            SaveAsk::Unreadable(n) => format!("SAVE {n} can't be read. Save over it? It cannot be brought back."),
            SaveAsk::Newer(n) => format!("SAVE {n} was made by a newer version of the game. Save over it? It cannot be brought back."),
            SaveAsk::NeedsNewMaps(n) => format!("SAVE {n} needs the new maps and Setup. Save over it? It cannot be brought back."),
        }
    }
    pub fn save(&self) -> usize {
        match self {
            SaveAsk::Firered(n) | SaveAsk::Overwrite(n) | SaveAsk::Other(n, _) | SaveAsk::Unreadable(n) | SaveAsk::Newer(n) | SaveAsk::NeedsNewMaps(n) => *n,
        }
    }
    /// The answer highlighted when it opens: YES for FireRed's own questions, NO where a game is lost (V3-3).
    pub fn starts_on_yes(&self) -> bool {
        matches!(self, SaveAsk::Firered(_) | SaveAsk::Overwrite(_))
    }
    /// After YES: the next question (FireRed's overwrite question, when a save is there), or None to save now.
    pub fn after_yes(&self, has_save: bool) -> Option<SaveAsk> {
        match self {
            SaveAsk::Firered(n) if has_save => Some(SaveAsk::Overwrite(*n)),
            _ => None,
        }
    }
}

/// What A on SAVE `n` of SAVE's menu does (V3-7): an empty save is written at once; this game's own save after
/// FireRed's question; another game's after V3-3's; one that can't be read after V3-10's; a newer version's after
/// V3-14's.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum Pick {
    SaveNow,
    Ask(SaveAsk),
}

pub(super) fn pick(n: usize, card: &super::files::Card, own: bool) -> Pick {
    use super::files::Card;
    match card {
        Card::Empty => Pick::SaveNow,
        Card::Newer => Pick::Ask(SaveAsk::Newer(n)),
        Card::NeedsNewMaps => Pick::Ask(SaveAsk::NeedsNewMaps(n)),
        _ if own => Pick::Ask(SaveAsk::Firered(n)),
        Card::Game(s) | Card::Damaged(s) => Pick::Ask(SaveAsk::Other(n, super::files::facts(s))),
        Card::Unreadable => Pick::Ask(SaveAsk::Unreadable(n)),
    }
}

/// Whether SAVE `n` holds this game (review N1): the save it came from or last saved to, or another save of the
/// same playthrough (its trainer ID), such as an older one; saving there asks FireRed's own questions, not V3-3's
/// "holds another game", which would be untrue.
pub(super) fn holds_this_game(session: &persistence::Session, n: usize, card: &super::files::Card) -> bool {
    use super::files::Card;
    session.is_own(n) || matches!(card, Card::Game(s) | Card::Damaged(s) if s.trainer_id == session.state.trainer_id)
}

/// V3-8: F5 writes this game's own current save at once, with no menu and no question; with no save of its own
/// yet it opens SAVE's menu instead (false). A save that is none of SAVE 1 to 3 (a test run's) is written at once.
pub(super) fn quick_save_direct(session: &persistence::Session) -> bool {
    session.manual().is_none_or(|n| session.is_own(n))
}

/// The save SAVE's menu highlights when it opens (V3-7): this game's own (CURRENT), else the one it proposes.
pub(super) fn first_pick(own: Option<usize>, proposed: Option<usize>) -> usize {
    own.or(proposed).unwrap_or(1).clamp(1, super::files::MANUAL)
}

/// One press on SAVE's menu (V3-7): Up / Down move with wrap-around (a column); Space chooses; B, Esc and
/// the Menu button (Enter) go back to the start menu.
pub(super) fn pick_press(n: usize, p: Press) -> (usize, Option<bool>) {
    let count = super::files::MANUAL;
    match p {
        Press::Up => ((n + count - 2) % count + 1, None),
        Press::Down => (n % count + 1, None),
        Press::Choose => (n, Some(true)),
        Press::Back => (n, Some(false)),
        Press::PartyOrder => (n, None),
    }
}

/// One press while SAVE's question is asked: the highlighted answer after it (true = YES), and the answer
/// given: Some(true) saves, Some(false) goes back to the menu, None keeps asking.
pub(super) fn ask(yes: bool, p: Press) -> (bool, Option<bool>) {
    match p {
        // YES is the left answer and NO the right one, and the ends stop (FireRed's NoWrap yes / no).
        Press::Up => (answer(yes, Dir::Left), None),
        Press::Down => (answer(yes, Dir::Right), None),
        Press::Choose => (yes, Some(yes)),
        Press::Back => (yes, Some(false)),
        Press::PartyOrder => (yes, None),
    }
}

/// The keyboard on SAVE's question: left or right move between YES and NO; Space or Enter answers
/// what is highlighted; Esc, Backspace or Shift is NO. (The controller's Menu button arrives as Backspace
/// there, so it never answers YES: gamepad.rs.)
pub(super) fn ask_key(key: KeyCode) -> Option<Press> {
    match key {
        // YES and NO are side by side (BL-3244): left and right answer between them, up and down do nothing.
        KeyCode::ArrowLeft | KeyCode::KeyA => Some(Press::Up),
        KeyCode::ArrowRight | KeyCode::KeyD => Some(Press::Down),
        KeyCode::Space | KeyCode::Enter => Some(Press::Choose),
        KeyCode::Escape | KeyCode::Backspace | KeyCode::ShiftLeft => Some(Press::Back),
        _ => None,
    }
}

/// A field move has begun from the party card and is still running: its chosen object, a technique's line or scene, DIG, TELEPORT, SWEET SCENT, FLY's town map, the
/// Dotted Hole's CUT, SURF, WATERFALL, FLASH.
fn field_move_begun(field: &super::field_screen::Field) -> bool {
    field.hm_use.is_some()
        || field.fx.is_some()
        || field.surf_use.is_some()
        || field.waterfall_use
        || field.flash_use
        || field.dotted_door
        || field.field_move.is_some()
        || field.dig.is_some()
        || field.teleport_use.is_some()
        || field.sweet_use.is_some()
        || field.town_map != 0
}

/// The party card closed because a field move began from it: the menu is not handed back (P04, BUG-096401d7).
fn leaves_every_menu(back: Option<Back>, team_open: bool, field_move_running: bool) -> bool {
    back == Some(Back::Team) && !team_open && field_move_running
}

/// Where the menu returns once a screen it opened closes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Back {
    Team,
    Bag,
    Card,
    Dex,
    Settings,
}

impl StartMenu {
    /// A use that ends in the field (the BICYCLE, RIDE) leaves every menu: nothing is handed back to this one.
    pub(super) fn forget_back(&mut self) {
        self.back_to = None;
    }
    /// The menu is open, or a screen it opened (the team, the bag, the Pokedex, the card) is, with the menu to come back to: the
    /// world waits (the day and night clock stands still, TD-2).
    pub(super) fn holds_the_world(&self) -> bool {
        self.open || self.back_to.is_some()
    }
}

#[derive(Resource, Default)]
pub(super) struct StartMenu {
    pub open: bool,
    /// The entry the cursor was on (kept between openings, as in FireRed).
    last: Option<Entry>,
    cursor: usize,
    back_to: Option<Back>,
    /// Opened or closed this frame: the key that did it must not also act on the field.
    pub just_changed: bool,
    /// HELP was chosen: the help window opens next (help_screen::open_from_menu takes this).
    pub help_request: bool,
    /// The help window is up over the field: the field stands still (mirrored from help_screen each frame).
    pub help_showing: bool,
    root: Option<Entity>,
    /// What the drawn menu shows; it is drawn again when this changes.
    drawn: Option<String>,
    /// The kinds the portraits were drawn for.
    portrait_keys: Vec<String>,
    portraits_drawn: bool,
    /// Seconds of play not yet counted into the save.
    play_fraction: f32,
    /// SAVE's menu is open (V3-7), with this save (1 to 3) highlighted.
    pub picking: Option<usize>,
    /// A question about the chosen save is open, with YES (true) or NO highlighted.
    pub asking: Option<bool>,
    /// Which question it is.
    pub save_ask: Option<SaveAsk>,
    /// A click on SAVE's menu this frame (chosen as A would).
    click: bool,
    /// EXIT's question is open, with this answer highlighted (BL-3060).
    pub leaving: Option<usize>,
    /// SAVE's dialog was opened by a script (`special Field_AskSaveTheGame`, FireRed's save prompt before a link): it answers in VAR_RESULT
    /// (TRUE saved, FALSE not) and closes the whole menu when it ends, saved or not (start_menu.c task50_save_game).
    pub script_save: bool,
}

impl StartMenu {
    /// The highlighted entry of the list the menu really shows (`menu_list`: Modern puts TOWN MAP after BAG once the Town Map is held, which
    /// `current`'s `menu_entries` list leaves out, so from TOWN MAP down it names the entry one row up: BUG-ba10f72c, the FLY walk pressed DOWN for ever).
    pub fn current_shown(&self, state: &firered_native_prototype::core::State, data: &firered_native_prototype::core::Data) -> Option<Entry> {
        let list = menu_list(state, data);
        list.get(self.cursor.min(list.len().saturating_sub(1))).copied()
    }
    /// The highlighted entry (the smokes walk the menu by entry, not by counting presses).
    pub fn current(&self, has_team: bool, has_dex: bool) -> Option<Entry> {
        let list = menu_entries(has_team, has_dex);
        list.get(self.cursor.min(list.len().saturating_sub(1))).copied()
    }
    /// SAVE (and F5 with no save of this game's own yet) opens SAVE's menu (V3-7, V3-8), on the save this game
    /// last used (CURRENT), else on the one it proposes. With saving off it does nothing.
    pub fn open_save(&mut self, session: &persistence::Session) {
        let Some(proposed) = session.manual() else {
            // A save that is none of SAVE 1 to 3 (a test run's own file): FireRed's questions alone, as before.
            self.picking = None;
            self.asking = Some(true);
            self.save_ask = Some(SaveAsk::Firered(0));
            return;
        };
        let own = (1..=super::files::MANUAL).find(|n| session.is_own(*n));
        self.picking = Some(first_pick(own, Some(proposed)));
        self.asking = None;
        self.save_ask = None;
    }
    /// A script's save prompt (`special Field_AskSaveTheGame`): SAVE's dialog opens over the field, VAR_RESULT is FALSE until a save is made.
    pub fn open_save_for_script(&mut self, session: &mut persistence::Session) {
        self.open_save(session);
        self.open = true;
        self.just_changed = true;
        self.script_save = true;
        let _ = session.state.events.var_set(0x800d, 0);
    }
    /// The script's save prompt ends: the whole menu closes and VAR_RESULT says whether a game was saved. Nothing happens for a menu the player opened.
    fn end_script_save(&mut self, session: &mut persistence::Session, saved: bool) {
        if std::mem::take(&mut self.script_save) {
            let _ = session.state.events.var_set(0x800d, u16::from(saved));
            self.picking = None;
            self.asking = None;
            self.save_ask = None;
            self.open = false;
            self.just_changed = true;
        }
    }
    /// The field leaves the keys alone while the menu is open or changed this frame.
    /// The menu's drawn screen, for the smoke's fit check.
    pub fn root(&self) -> Option<Entity> {
        self.root
    }
    pub fn blocks_field(&self) -> bool {
        self.open || self.just_changed || self.help_showing
    }
}

/// Where the menu may open: where you can walk (as the Team screen, D-40), not on the Team screen.
fn can_open(p: &Preferences, s: &Simulation, battle: &battle_screen::Screen, returning: bool, field: &field_screen::Field, _session: &persistence::Session, team: &team_screen::Team) -> bool {
    !p.menu
        && !p.title
        && !team.open
        && !team.just_closed
        && !battle.active
        && !returning
        && !s.game.screen_held
        && field_screen::field_takes_keys(field, &s.game)
        && !s.game.busy()
}

/// Before the field's input: opens and closes the menu, moves the cursor, acts on a choice, comes back
/// after the Team screen or the settings, and counts play time.
#[allow(clippy::too_many_arguments)]
pub(super) fn controls(
    mut menu: ResMut<StartMenu>,
    keys: Res<ButtonInput<KeyCode>>,
    mut p: ResMut<Preferences>,
    mut s: ResMut<Simulation>,
    battle: Res<battle_screen::Screen>,
    mut field: ResMut<field_screen::Field>,
    mut session: ResMut<persistence::Session>,
    mut team: ResMut<team_screen::Team>,
    director: Res<super::battle_director::Director>,
    time: Res<Time<Real>>,
    mut bag: ResMut<super::bag_screen::BagScreen>,
    mut card: ResMut<super::trainer_card::TrainerCard>,
    mut dex: ResMut<super::pokedex_screen::PokedexScreen>,
    (boxes, mut title): (Res<super::boxes_screen::BoxesScreen>, ResMut<super::launcher::Launcher>),
    hand: Res<super::hand_back::HandBack>,
) {
    let menu = &mut *menu;
    menu.just_changed = false;
    // Play time (the top-left chip; saved with the game), once a game is under way.
    if !session.state.party.is_empty() {
        menu.play_fraction += time.delta_secs();
        let whole = menu.play_fraction.floor();
        if whole >= 1. {
            let before = session.state.play_seconds;
            session.state.play_seconds = before.saturating_add(whole as u64);
            menu.play_fraction -= whole;
            // JE-5: a game day (an hour of play, pokerus::GAME_DAY_SECONDS) counts the team's POKeRUS down; Pokemon in the PC keep theirs.
            let days = firered_native_prototype::pokerus::days_between(before, session.state.play_seconds);
            // The boxes' Summary lends the party its copies: the days count the player's own team, not them.
            if days > 0 && session.state.rules().modern_extras() && !session.party_lent {
                firered_native_prototype::pokerus::new_days(&mut session.state.party, days);
            }
        }
        // The Trainer Tower's timer counts the real seconds while a run is on (HOOK(timer): trainer_tower.rs `Tower::tick`).
        session.state.tower.tick(f64::from(time.delta_secs()));
    }
    // A field move used from the party card (CUT, SURF, WATERFALL, FLASH...) ends in the field and leaves every menu, as the BICYCLE and RIDE do (forget_back):
    // the menu is not handed back, or it reopens over the move's line and a press opens the party list again (P04, BUG-096401d7: the CUT on the Dotted Hole's
    // door never ran, the game stayed locked). Every way a field move begins from the card is named: the chosen move (STRENGTH, ROCK SMASH, a script's), DIG, TELEPORT,
    // SWEET SCENT, FLY's town map, the Dotted Hole's CUT, as well as the scenes of CUT, SURF, WATERFALL and FLASH.
    if leaves_every_menu(menu.back_to, team.open, field_move_begun(&field)) {
        menu.forget_back();
    }
    // Back from a screen the menu opened.
    match menu.back_to {
        // Not while the boxes' Summary has the POKéMON screen: its B closes the screen for the frame before the boxes put it back.
        Some(Back::Team) if !team.open && !boxes.viewing() => {
            menu.back_to = None;
            menu.open = true;
            menu.just_changed = true;
            return;
        }
        Some(Back::Dex) if !dex.open => {
            menu.back_to = None;
            menu.open = true;
            menu.just_changed = true;
            return;
        }
        Some(Back::Card) if !card.open => {
            menu.back_to = None;
            menu.open = true;
            menu.just_changed = true;
            return;
        }
        Some(Back::Bag) if !bag.open => {
            menu.back_to = None;
            menu.open = true;
            menu.just_changed = true;
            return;
        }
        Some(Back::Settings) if !p.menu => {
            menu.back_to = None;
            menu.open = true;
            menu.just_changed = true;
            return;
        }
        Some(_) => return,
        None => {}
    }
    // A screen that handed back to the menu this frame spent the key (hand_back.rs).
    if hand.keys_used() {
        return;
    }
    let list = menu_list(&session.state, &session.data);
    if !menu.open {
        if keys.just_pressed(KeyCode::Enter) && !boxes.blocks_field() && can_open(&p, &s, &battle, director.returning(), &field, &session, &team) {
            menu.open = true;
            menu.just_changed = true;
            menu.cursor = menu.last.and_then(|e| list.iter().position(|x| *x == e)).unwrap_or(0);
        }
        return;
    }
    if battle.active {
        menu.open = false;
        menu.just_changed = true;
        return;
    }
    // EXIT's question (BL-3060): A, Space or Enter takes the highlighted answer (as on SAVE's question), B is
    // CANCEL. Both ways of leaving ask FireRed's save question first, as RETURN TO TITLE does.
    if let Some(cursor) = menu.leaving {
        let pressed = [
            (KeyCode::ArrowUp, Press::Up),
            (KeyCode::KeyW, Press::Up),
            (KeyCode::ArrowDown, Press::Down),
            (KeyCode::KeyS, Press::Down),
            (KeyCode::Space, Press::Choose),
            (KeyCode::Enter, Press::Choose),
            (KeyCode::Escape, Press::Back),
            (KeyCode::Backspace, Press::Back),
            (KeyCode::ShiftLeft, Press::Back),
        ]
        .into_iter()
        .find(|(k, _)| keys.just_pressed(*k));
        if let Some((_, pr)) = pressed {
            let (cursor, answer) = leave_press(cursor, pr);
            menu.leaving = Some(cursor);
            match answer {
                Some(Leave::Stay) => menu.leaving = None,
                Some(leave) => {
                    menu.leaving = None;
                    menu.open = false;
                    menu.just_changed = true;
                    if leave == Leave::Title { title.ask_return(true) } else { title.quit(session.quit_question_needed(&s.game)) }
                }
                None => {}
            }
        }
        return;
    }
    let clicked = std::mem::take(&mut menu.click);
    // SAVE's question about the chosen save (ask_key): A, Space or Enter answers what is highlighted; B is NO,
    // back to SAVE's menu.
    if let (Some(yes), Some(what)) = (menu.asking, menu.save_ask.clone()) {
        let press = if clicked { Some(Press::Choose) } else { keys.get_just_pressed().find_map(|k| ask_key(*k)) };
        if let Some(pr) = press {
            let (yes, answer) = ask(yes, pr);
            menu.asking = Some(yes);
            match answer {
                Some(true) => match what.after_yes(session.has_save() || what.save() != 0) {
                    Some(next) => {
                        menu.asking = Some(next.starts_on_yes());
                        menu.save_ask = Some(next);
                    }
                    None => {
                        // As F5: the line shows in the text box once the menu closes.
                        session.choose_manual(what.save());
                        let saved = session.save_now(&s.game);
                        session.say_saved(&saved);
                        menu.end_script_save(&mut session, saved.is_ok());
                        menu.asking = None;
                        menu.save_ask = None;
                        menu.picking = None;
                        menu.open = false;
                        menu.just_changed = true;
                    }
                },
                Some(false) => {
                    menu.asking = None;
                    menu.save_ask = None;
                    // A script's prompt ends on NO (task50_save_game: SAVECB_RETURN_CANCEL gives FALSE).
                    menu.end_script_save(&mut session, false);
                }
                None => {}
            }
        }
        return;
    }
    // SAVE's menu (V3-7): SAVE 1 to SAVE 3; A saves into the highlighted one (asking first where it must).
    if let Some(n) = menu.picking {
        let pressed = [
            (KeyCode::ArrowUp, Press::Up),
            (KeyCode::KeyW, Press::Up),
            (KeyCode::ArrowDown, Press::Down),
            (KeyCode::KeyS, Press::Down),
            (KeyCode::Space, Press::Choose),
            (KeyCode::Enter, Press::Back),
            (KeyCode::Escape, Press::Back),
            (KeyCode::Backspace, Press::Back),
            (KeyCode::ShiftLeft, Press::Back),
        ]
        .into_iter()
        .find(|(k, _)| keys.just_pressed(*k))
        .map(|(_, pr)| pr);
        let Some(pr) = (if clicked { Some(Press::Choose) } else { pressed }) else { return };
        let (n, answer) = pick_press(n, pr);
        menu.picking = Some(n);
        match answer {
            Some(true) => {
                let card = super::files::card(&session.folder(), super::files::Slot::Manual(n), &s.world);
                match pick(n, &card, holds_this_game(&session, n, &card)) {
                    Pick::SaveNow => {
                        session.choose_manual(n);
                        let saved = session.save_now(&s.game);
                        session.say_saved(&saved);
                        menu.end_script_save(&mut session, saved.is_ok());
                        menu.picking = None;
                        menu.open = false;
                        menu.just_changed = true;
                    }
                    Pick::Ask(what) => {
                        menu.asking = Some(what.starts_on_yes());
                        menu.save_ask = Some(what);
                    }
                }
            }
            Some(false) => {
                menu.picking = None;
                menu.end_script_save(&mut session, false);
            }
            None => {}
        }
        return;
    }
    let presses = [
        (KeyCode::ArrowUp, Press::Up),
        (KeyCode::KeyW, Press::Up),
        (KeyCode::ArrowDown, Press::Down),
        (KeyCode::KeyS, Press::Down),
        (KeyCode::Space, Press::Choose),
        (KeyCode::Enter, Press::Back),
        (KeyCode::Escape, Press::Back),
        (KeyCode::Backspace, Press::Back),
        (KeyCode::ShiftLeft, Press::Back),
        (KeyCode::KeyT, Press::PartyOrder),
    ];
    for (key, pr) in presses {
        if !keys.just_pressed(key) {
            continue;
        }
        let (cursor, action) = press(&list, menu.cursor, pr);
        menu.cursor = cursor;
        menu.last = list.get(cursor).copied();
        match action {
            Action::Stay => {}
            Action::Close => {
                menu.open = false;
                menu.just_changed = true;
            }
            Action::Open(Entry::Pokemon) => {
                menu.open = false;
                menu.just_changed = true;
                // The POKéMON screen with its actions (X / T opens it straight into party order instead).
                team.open_at(false);
                menu.back_to = Some(Back::Team);
            }
            Action::Open(Entry::Pokedex) => {
                menu.open = false;
                menu.just_changed = true;
                dex.open = true;
                menu.back_to = Some(Back::Dex);
            }
            Action::Open(Entry::Player) => {
                menu.open = false;
                menu.just_changed = true;
                card.open = true;
                menu.back_to = Some(Back::Card);
            }
            Action::Open(Entry::Bag) => {
                menu.open = false;
                menu.just_changed = true;
                bag.open_bag();
                menu.back_to = Some(Back::Bag);
            }
            // The TOWN MAP (owner D-1056): the map opens as the bag's item opens it; choosing a place flies there only where the technique is on
            // and FireRed allows FLY (`field_move::menu_fly`); B is the field.
            Action::Open(Entry::TownMap) => {
                field.town_map = 1;
                field.town_map_item = true;
                field.town_map_menu_fly = firered_native_prototype::field_move::menu_fly(&session.data, &session.state, &s.world, &s.game.map).is_some();
                menu.leave_for_field();
            }
            Action::Open(Entry::Option) => {
                menu.open = false;
                menu.just_changed = true;
                p.menu = true;
                p.reset_pending = false;
                menu.back_to = Some(Back::Settings);
            }
            // StartMenuSafariZoneRetireCallback (start_menu.c 546-552): the menu closes and SafariZoneRetirePrompt runs its script.
            Action::Open(Entry::Retire) => {
                menu.open = false;
                menu.just_changed = true;
                s.game.pending_script = Some((firered_native_prototype::safari::RETIRE_SCRIPT.into(), "Safari".into()));
            }
            // The HELP SYSTEM: the menu is left and the help window opens over the field (help_screen::open_from_menu reads the request).
            Action::Open(Entry::Help) => {
                menu.leave_for_field();
                menu.help_request = true;
            }
            Action::Open(Entry::Save) => menu.open_save(&session),
            Action::Open(Entry::Exit) => menu.leaving = Some(0),
        }
        break;
    }
}

/// The map's name as the chip shows it ("ROUTE 1").
pub(super) fn place(s: &Simulation) -> String {
    s.world.maps.iter().find(|m| m.id == s.game.map).map_or_else(|| s.game.map.to_uppercase(), |m| m.name.to_uppercase())
}

/// The picture of party member `m`, on the card of row `i`: by the Pokemon's kind, as the party screen does. After a swap the set still holds its
/// pictures in the old slot order (`portraits_for_team` draws nothing again for a reorder), so the row's slot says nothing of its picture.
pub(super) fn card_portrait(portraits: &portraits::Portraits, server: &AssetServer, data: &firered_native_prototype::core::Data, m: &firered_native_prototype::core::Pokemon, i: usize) -> parts::Portrait {
    portraits.picture_of(server, i, &if m.is_egg { "egg".to_string() } else { super::models::pokemon_key(data, m) })
}

/// Draws the menu while it is open (and its portraits once per team), removes it when it closes.
#[allow(clippy::too_many_arguments)]
pub(super) fn draw(
    mut c: Commands,
    mut menu: ResMut<StartMenu>,
    session: Res<persistence::Session>,
    s: Res<Simulation>,
    fonts: Option<Res<Fonts>>,
    icons: Option<Res<Icons>>,
    pad: Res<super::gamepad::Pad>,
    portraits: Res<portraits::Portraits>,
    server: Res<AssetServer>,
) {
    let menu = &mut *menu;
    if !menu.open {
        if let Some(root) = menu.root.take() {
            c.entity(root).despawn();
        }
        menu.drawn = None;
        return;
    }
    let (Some(fonts), Some(icons)) = (fonts, icons) else { return };
    let list = menu_list(&session.state, &session.data);
    let cursor = menu.cursor.min(list.len().saturating_sub(1));
    let pad_ui = pad.shows_pad();
    let state = format!(
        "{cursor} {list:?} {:?} {:?} {} {} {} {} {pad_ui} {} {:?}",
        (menu.picking, menu.asking, &menu.save_ask, menu.leaving),
        session.manual(),
        session.state.money,
        session.state.play_seconds / 60,
        place(&s),
        portraits.done,
        session.state.party.iter().map(|m| format!("{}:{}:{}:{}", m.species, m.level, m.hp, m.status)).collect::<Vec<_>>().join(","),
        (session.state.safari_steps, session.state.safari_balls)
    );
    if menu.drawn.as_ref() == Some(&state) {
        return;
    }
    if let Some(root) = menu.root.take() {
        c.entity(root).despawn();
    }
    menu.drawn = Some(state);
    let kit = Kit { fonts: &fonts, icons: &icons, mock: false };
    let cards: Vec<CardInfo> = session
        .state
        .party
        .iter()
        .enumerate()
        .map(|(i, m)| (i, m, CardInfo {
            name: super::battle_screen::party_name_of(&session.data, m),
            level: m.level,
            hp: m.hp,
            max_hp: m.stats[0],
            gender: gender(&session.data, m),
            status: firered_native_prototype::pokerus::ailment(m.hp, m.status, m.pokerus),
            portrait: Some(card_portrait(&portraits, &server, &session.data, m, i)),
            tag: None,
            held: firered_native_prototype::held_items::mark(&session.data, m.held_item),
        }))
        .map(|(_, m, info)| if m.is_egg { super::ui_parts::egg_card(info, portraits.egg_icon()) } else { info })
        .collect();
    let time = play_clock(session.state.play_seconds);
    let money = firered_native_prototype::money(session.state.money);
    use bevy::input::gamepad::GamepadButton as Gb;
    let mut prompts: Vec<(&str, &str)> = match (pad_ui, menu.picking.is_some() || menu.asking.is_some() || menu.leaving.is_some()) {
        (true, false) => vec![(pad.name(Gb::South), "OK"), (pad.name(Gb::East), "BACK"), (pad.name(Gb::West), "PARTY ORDER")],
        (true, true) => vec![(pad.name(Gb::South), "OK"), (pad.name(Gb::East), "BACK")],
        // On the list Enter closes the menu (it opened it), so OK is Space alone here.
        (false, false) => vec![("Space", "OK"), (super::prompt_keys::BACK, "BACK"), ("T", "PARTY ORDER")],
        (false, true) => vec![(super::prompt_keys::OK, "OK"), (super::prompt_keys::BACK, "BACK")],
    };
    // On SAVE's menu Space is its OK too (Enter goes back, as on the list).
    if menu.picking.is_some() && menu.asking.is_none() && !pad_ui {
        prompts[0] = ("Space", "OK");
    }
    let help = list.get(cursor).map_or("", |e| e.help());
    // SAVE's menu (V3-7): each save's name, CURRENT on this game's own, and FireRed's facts or what it is.
    let own = (1..=super::files::MANUAL).find(|n| session.is_own(*n));
    let this_game = {
        let st = &session.state;
        let badges = (0..8u16).filter(|i| st.events.flag_get(super::trainer_card::FIRST_BADGE_FLAG + i)).count();
        save_facts(st.player_name(), badges, usize::from(st.pokedex.count(true, st.national_pokedex_enabled())), st.play_seconds)
    };
    let save_cards: Vec<(String, String, String)> = if menu.picking.is_some() {
        (1..=super::files::MANUAL)
            .map(|n| {
                let card = super::files::card(&session.folder(), super::files::Slot::Manual(n), &s.world);
                save_card(n, &card, own == Some(n))
            })
            .collect()
    } else {
        Vec::new()
    };
    let root = c
        .spawn((
            Node { position_type: PositionType::Absolute, width: percent(100.), height: percent(100.), ..default() },
            GlobalZIndex(t::MENU_Z),
        ))
        .with_children(|root| {
            parts::dim(root);
            root.spawn(Node { position_type: PositionType::Absolute, left: px(t::MARGIN), top: px(t::CHIP_TOP), ..default() })
                .with_children(|x| parts::info_chip(x, &kit, Icon::Place, &place(&s), Some(&time)));
            root.spawn(Node { position_type: PositionType::Absolute, right: px(t::MARGIN), top: px(t::CHIP_TOP), ..default() })
                .with_children(|x| parts::info_chip(x, &kit, Icon::Coin, &money, None));
            // The Safari Zone game's window (DrawSafariZoneStatsWindow, gText_MenuSafariStats): the steps and the balls left.
            if session.state.events.flag_get(firered_native_prototype::safari::SAFARI_MODE_FLAG) {
                root.spawn(Node { position_type: PositionType::Absolute, left: px(t::MARGIN), top: px(t::CHIP_TOP + 56.), ..default() }).with_children(|x| {
                    parts::panel(x, Node { flex_direction: FlexDirection::Column, padding: UiRect::all(px(t::PANEL_PAD)), ..default() }, |b| {
                        for line in firered_native_prototype::safari::stats_text(session.state.safari_steps, session.state.safari_balls).lines() {
                            b.spawn(kit.text(t::BODY, line, t::INK));
                        }
                    });
                });
            }
            root.spawn(Node {
                position_type: PositionType::Absolute,
                left: px(t::MARGIN),
                top: px(t::COLUMN_TOP),
                width: px(t::CARD_W),
                flex_direction: FlexDirection::Column,
                row_gap: px(t::GAP_CARDS),
                ..default()
            })
            .with_children(|p| {
                for info in &cards {
                    parts::card(p, &kit, info, if info.hp == 0 { CardState::Fainted } else { CardState::Normal }, Accent::Flame);
                }
            });
            root.spawn(Node {
                position_type: PositionType::Absolute,
                right: px(t::MARGIN),
                top: px(t::COLUMN_TOP),
                width: px(t::MENU_W),
                flex_direction: FlexDirection::Column,
                row_gap: px(t::GAP_BUTTONS),
                ..default()
            })
            .with_children(|m| {
                for (i, e) in list.iter().enumerate() {
                    let (icon, accent) = e.icon();
                    // FireRed's menu names the player by the save's name (Y-6).
                    let label = if *e == Entry::Player { session.state.player_name() } else { e.label() };
                    parts::menu_button(m, &kit, label, icon, accent, i == cursor, Accent::Flame);
                }
            });
            parts::help_line(root, &kit, help);
            parts::prompt_bar(root, &kit, &prompts);
            parts::version_mark(root, &kit);
            // EXIT's question (BL-3060), where SAVE's stands: the question and its three answers.
            if let Some(cursor) = menu.leaving {
                root.spawn(Node {
                    position_type: PositionType::Absolute,
                    width: percent(100.),
                    height: percent(100.),
                    padding: UiRect::right(px(t::MARGIN + t::MENU_W + t::GAP_BUTTONS)),
                    justify_content: JustifyContent::Center,
                    align_items: AlignItems::Center,
                    ..default()
                })
                .with_children(|q| {
                    parts::panel(q, Node { width: px(t::DIALOG_W), flex_direction: FlexDirection::Column, padding: UiRect::all(px(t::PANEL_PAD)), row_gap: px(t::PANEL_ROW_GAP), ..default() }, |b| {
                        b.spawn(kit.text(t::BODY, LEAVE_QUESTION, t::INK));
                        for (i, choice) in LEAVE_CHOICES.iter().enumerate() {
                            parts::panel_button(b, &kit, choice, i == cursor, Accent::Flame);
                        }
                    });
                });
            }
            // SAVE's menu and its question, in the middle of the space left of the menu column, so they never
            // cover the highlighted SAVE row (Fable's review).
            if menu.picking.is_some() || menu.asking.is_some() {
                root.spawn(Node {
                    position_type: PositionType::Absolute,
                    width: percent(100.),
                    height: percent(100.),
                    padding: UiRect::right(px(t::MARGIN + t::MENU_W + t::GAP_BUTTONS)),
                    justify_content: JustifyContent::Center,
                    align_items: AlignItems::Center,
                    ..default()
                })
                .with_children(|q| {
                    q.spawn(Node { flex_direction: FlexDirection::Column, align_items: AlignItems::Center, row_gap: px(t::GAP_BUTTONS), ..default() }).with_children(|col| {
                        if let Some(picked) = menu.picking {
                            parts::panel(col, Node { width: px(t::DIALOG_W), flex_direction: FlexDirection::Column, padding: UiRect::all(px(t::PANEL_PAD / 2.)), row_gap: px(6.), ..default() }, |list| {
                                list.spawn(kit.text(t::TAB, "SAVE", t::INK_SOFT));
                                for (i, (name, place, facts)) in save_cards.iter().enumerate() {
                                    let n = i + 1;
                                    parts::list_row_with(list, &kit, Icon::Save, name, place, n == picked, Accent::Teal, t::DIALOG_W - t::PANEL_PAD, (Button, SaveCard(n)));
                                    list.spawn(kit.text(t::BODY_SMALL, facts.clone(), t::INK_SOFT));
                                }
                            });
                        }
                        if let (Some(yes), Some(what)) = (menu.asking, &menu.save_ask) {
                            // FireRed's box beside its question: this game's player, badges, Pokedex and time
                            // (BL-3025 point 6).
                            parts::panel(col, Node { width: px(t::DIALOG_W), flex_direction: FlexDirection::Column, padding: UiRect::all(px(t::PANEL_PAD)), row_gap: px(2.), ..default() }, |rows| {
                                for (label, value) in &this_game {
                                    rows.spawn(Node { width: percent(100.), justify_content: JustifyContent::SpaceBetween, ..default() }).with_children(|r| {
                                        r.spawn(kit.text(t::BODY, *label, t::INK_SOFT));
                                        r.spawn(kit.text(t::BODY, value.clone(), t::INK));
                                    });
                                }
                            });
                            parts::dialog(col, &kit, &what.question(), yes, None, Accent::Teal);
                        }
                    });
                });
            }
        })
        .id();
    menu.root = Some(root);
}

/// A save's card in SAVE's menu (V3-7): its name (with CURRENT on this game's own), its place, and FireRed's facts
/// (the player, badges, POKéDEX, time played) or what it is.
pub(super) fn save_card(n: usize, card: &super::files::Card, current: bool) -> (String, String, String) {
    use super::files::Card;
    let name = if current { format!("SAVE {n}  ·  CURRENT") } else { format!("SAVE {n}") };
    match card {
        Card::Game(s) | Card::Damaged(s) => (
            name,
            super::launcher::short_place(&s.place),
            format!("{}  ·  BADGES {}  ·  POKéDEX {}  ·  {}", s.player, s.badges, s.pokedex, play_clock(s.play_seconds)),
        ),
        Card::Empty => (name, String::new(), "No save".into()),
        other => (name, String::new(), super::launcher::card_line(other).unwrap_or_default().to_string()),
    }
}

/// A save's card in SAVE's menu, for the mouse.
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct SaveCard(pub usize);

/// The mouse on SAVE's menu (V3-7): moving over a card or an answer highlights it; a left click chooses it as A
/// would; a right click goes back as B.
pub(super) fn save_menu_mouse(
    cards: Query<(&Interaction, &SaveCard), Changed<Interaction>>,
    answers: Query<(&Interaction, &parts::DialogAnswer), Changed<Interaction>>,
    mut moved: MessageReader<bevy::window::CursorMoved>,
    buttons: Res<ButtonInput<MouseButton>>,
    mut menu: ResMut<StartMenu>,
) {
    let moving = moved.read().count() > 0;
    if menu.picking.is_none() && menu.asking.is_none() {
        return;
    }
    if buttons.just_pressed(MouseButton::Right) {
        if menu.asking.is_some() {
            menu.asking = None;
            menu.save_ask = None;
        } else if !menu.script_save {
            menu.picking = None;
        }
        return;
    }
    if menu.asking.is_some() {
        for (interaction, answer) in &answers {
            if *interaction == Interaction::None || (*interaction == Interaction::Hovered && !moving) {
                continue;
            }
            menu.asking = Some(answer.0);
            menu.click |= *interaction == Interaction::Pressed;
        }
        return;
    }
    for (interaction, card) in &cards {
        if *interaction == Interaction::None || (*interaction == Interaction::Hovered && !moving) {
            continue;
        }
        menu.picking = Some(card.0);
        menu.click |= *interaction == Interaction::Pressed;
    }
}

/// FireRed's facts beside SAVE's question, for the game being saved: PLAYER, BADGES, POKéDEX, TIME.
pub(super) fn save_facts(player: &str, badges: usize, pokedex: usize, play_seconds: u64) -> Vec<(&'static str, String)> {
    vec![("PLAYER", player.into()), ("BADGES", badges.to_string()), ("POKéDEX", pokedex.to_string()), ("TIME", play_clock(play_seconds))]
}

/// Play time as hours and minutes ("3:42"), as FireRed's Trainer Card writes it.
pub(super) fn play_clock(secs: u64) -> String {
    format!("{}:{:02}", secs / 3600, secs / 60 % 60)
}

/// The Pokémon's gender from its personality and its kind's gender ratio (pokemon.c GetGenderFromSpeciesAndPersonality).
/// The kind's gender ratio is the u8 FireRed keeps (import_core.py): 0 male only, 254 female only, 255
/// genderless, otherwise female when it is above the personality's low byte.
pub(super) fn gender(data: &firered_native_prototype::core::Data, m: &firered_native_prototype::core::Pokemon) -> Option<parts::Gender> {
    let ratio: u32 = data.species.get(&m.species)?.fields.get("genderRatio")?.trim().parse().ok()?;
    match ratio {
        255 => None,
        254 => Some(parts::Gender::Female),
        0 => Some(parts::Gender::Male),
        r if r > (m.personality & 0xFF) => Some(parts::Gender::Female),
        _ => Some(parts::Gender::Male),
    }
}

/// Draws the team's portraits whenever the team's kinds change (once per team, not on every opening),
/// so they are ready when the menu opens. The style sheet draws its own.
pub(super) fn portraits_for_team(
    mut c: Commands,
    mut menu: ResMut<StartMenu>,
    session: Res<persistence::Session>,
    sheet: Res<super::style_sheet::StyleSheet>,
    (mut portraits, catalog, mut images, parts_q): (ResMut<portraits::Portraits>, Option<Res<models::Catalog>>, ResMut<Assets<Image>>, Query<Entity, With<portraits::PortraitPart>>),
    server: Res<AssetServer>,
    welcome: Res<super::welcome_screen::WelcomeScreen>,
    title: Res<super::launcher::Launcher>,
) {
    if sheet.active() {
        return;
    }
    // By kind, whatever the player named them (a nickname is not a model); then, from the first screen on and while
    // Oak's welcome is up, OAK, the rival and NIDORAN F (S-3), drawn with the set before anyone can reach them.
    // An egg is drawn as an egg, never as what it will hatch into (BR-9): no model, FireRed's egg picture.
    let mut keys: Vec<String> = session.state.party.iter().map(|m| if m.is_egg { "egg".to_string() } else { models::pokemon_key(&session.data, m) }).collect();
    let extra = welcome.stage_keys(catalog.as_deref(), title.open);
    keys.extend(extra.iter().cloned());
    // The player's own picture is the save's: drawn again when a girl's game follows a boy's, or his hers.
    let girl = catalog.as_deref().is_some_and(|c| models::player_key(session.state.girl, |k| c.has(k)) == models::GIRL);
    if portraits.girl != girl {
        portraits.girl = girl;
        portraits.redraw = true;
    }
    // Drawn once even with no team yet: RED's picture for the Trainer Card comes with the set.
    if keys == menu.portrait_keys && menu.portraits_drawn && !portraits.redraw {
        return;
    }
    let Some(catalog) = catalog else { return };
    let team = keys.len() - extra.len();
    // Only the order changed (a swap, a move): the pictures follow the kinds, so nothing is drawn again.
    if menu.portraits_drawn && !portraits.redraw && portraits.done && portraits::only_reordered(&menu.portrait_keys, &keys, team) {
        menu.portrait_keys = keys;
        return;
    }
    portraits.draw_with(&mut c, &mut images, &server, &catalog, &keys[..team], &extra, &parts_q);
    menu.portrait_keys = keys;
    menu.portraits_drawn = true;
}

/// FireRed's battle-box word for a status (D-51).
pub(super) fn status_word(status: u32) -> Option<&'static str> {
    firered_native_prototype::battle::status_label_of(status)
}

/// 1240 -> "1,240".
#[cfg(test)]
mod tests {
    /// Under a warp's black the start menu does not open; from the light's start it does (BUG-5e1a7c68).
    #[test]
    fn the_start_menu_waits_for_the_light_after_a_warp() {
        use super::*;
        let world = firered_native_prototype::World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        let mut game = firered_native_prototype::Game::new(&world, "pallet");
        let session = persistence::Session::open(Default::default(), false, &mut game, &world);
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
        let (p, field, team) = (Preferences::load(Default::default()), field_screen::Field::new(0), team_screen::Team::default());
        let battle = battle_screen::Screen::new(false);
        sim.game.screen_held = true;
        assert!(!can_open(&p, &sim, &battle, false, &field, &session, &team), "in the black");
        sim.game.screen_held = false;
        assert!(can_open(&p, &sim, &battle, false, &field, &session, &team), "as the light begins");
    }

    /// P04, BUG-096401d7: a field move used from the party card (opened through START) leaves every menu; the menu is handed back only when no move runs.
    #[test]
    fn a_field_move_from_the_party_card_does_not_bring_the_start_menu_back() {
        use super::{leaves_every_menu, Back};
        assert!(leaves_every_menu(Some(Back::Team), false, true), "CUT began from the card: no menu comes back");
        assert!(!leaves_every_menu(Some(Back::Team), false, false), "B from the card goes back to the menu");
        assert!(!leaves_every_menu(Some(Back::Team), true, true), "the card is still open");
        assert!(!leaves_every_menu(Some(Back::Bag), false, true), "only the party card's way back is dropped");
    }

    /// Every way a field move begins from the card counts as running (CUT at the Dotted Hole's door, DIG, TELEPORT, SWEET SCENT, FLY, STRENGTH and ROCK SMASH's chosen
    /// object, SURF, WATERFALL, FLASH): a field with none running counts none.
    #[test]
    fn every_field_move_that_begins_from_the_party_card_is_seen_running() {
        use super::super::field_screen::Field;
        use super::field_move_begun;
        assert!(!field_move_begun(&Field::new(0)), "nothing runs");
        let each: Vec<(&str, Box<dyn Fn(&mut Field)>)> = vec![
            ("dotted door", Box::new(|f| f.dotted_door = true)),
            ("chosen object (STRENGTH, ROCK SMASH, CUT)", Box::new(|f| f.field_move = Some((1, 0)))),
            ("DIG", Box::new(|f| f.dig = Some(firered_native_prototype::escape::Destination { map: "x".into(), cell: firered_native_prototype::Cell(0, 0) }))),
            ("SWEET SCENT", Box::new(|f| f.sweet_use = Some(firered_native_prototype::field_move::Scent::default()))),
            ("FLY's town map", Box::new(|f| f.town_map = 1)),
            ("WATERFALL", Box::new(|f| f.waterfall_use = true)),
            ("FLASH", Box::new(|f| f.flash_use = true)),
        ];
        for (what, set) in each {
            let mut f = Field::new(0);
            set(&mut f);
            assert!(field_move_begun(&f), "{what}");
        }
    }
    use super::*;

    /// D-185 (BL-3067): the menu's entries and SAVE's YES / NO are in capitals, as FireRed has them.
    #[test]
    fn entries_are_in_capitals() {
        let all = [Entry::Pokedex, Entry::Pokemon, Entry::Bag, Entry::Player, Entry::Save, Entry::Option, Entry::Help, Entry::Exit];
        for e in all {
            assert!(!e.label().chars().any(|c| c.is_ascii_lowercase()), "{:?}", e.label());
        }
    }

    /// Owner D-1056: TOWN MAP is a main-menu entry right after BAG, only under Modern and only once the Town Map is held.
    #[test]
    fn town_map_is_a_menu_entry_only_in_modern_and_once_the_map_is_held() {
        use firered_native_prototype::core::{Data, Rules, State};
        let d = Data::source();
        let mut state = State::new(&d, 1, 2);
        let mut rng = firered_native_prototype::core::Rng { state: 3, calls: 0 };
        state.party = vec![firered_native_prototype::core::Pokemon::create(&d, &mut rng, d.ids["SPECIES_BULBASAUR"], 5, 31, Some(0), firered_native_prototype::core::OtId::Player, 1).unwrap()];
        assert!(!menu_list(&state, &d).contains(&Entry::TownMap), "no map yet");
        let id = d.ids["ITEM_TOWN_MAP"];
        state.bag.add(&d, &mut state.events, id, 1);
        let list = menu_list(&state, &d);
        let bag = list.iter().position(|e| *e == Entry::Bag).expect("BAG");
        assert_eq!(list[bag + 1], Entry::TownMap, "right after BAG");
        assert_eq!(list.iter().filter(|e| **e == Entry::TownMap).count(), 1);
        state.rules = Some(Rules::firered());
        assert!(!menu_list(&state, &d).contains(&Entry::TownMap), "FireRed original keeps the map in the bag");
    }

    /// BUG-ba10f72c (P12 round 136, P13 rounds 137-138): the story walker read the highlighted entry from `menu_entries`, which leaves TOWN MAP out, so with the cursor
    /// ON the TOWN MAP row it was told PLAYER, pressed DOWN for ever and never took the map for FLY. `current_shown` reads the list the menu shows.
    #[test]
    fn the_highlighted_entry_is_read_from_the_list_the_menu_shows() {
        use firered_native_prototype::core::{Data, State};
        let d = Data::source();
        let mut state = State::new(&d, 1, 2);
        let mut rng = firered_native_prototype::core::Rng { state: 3, calls: 0 };
        state.party = vec![firered_native_prototype::core::Pokemon::create(&d, &mut rng, d.ids["SPECIES_BULBASAUR"], 5, 31, Some(0), firered_native_prototype::core::OtId::Player, 1).unwrap()];
        let id = d.ids["ITEM_TOWN_MAP"];
        state.bag.add(&d, &mut state.events, id, 1);
        let list = menu_list(&state, &d);
        let at = list.iter().position(|e| *e == Entry::TownMap).expect("TOWN MAP");
        let mut menu = StartMenu::default();
        menu.cursor = at;
        assert_eq!(menu.current_shown(&state, &d), Some(Entry::TownMap));
        assert_ne!(menu.current(true, list.contains(&Entry::Pokedex)), Some(Entry::TownMap), "the old reading names the row above: the bug");
    }

    /// FireRed's box beside SAVE's question (BL-3025 point 6): the game being saved, in FireRed's order.
    #[test]
    fn save_s_box_shows_firered_s_four_facts() {
        let f = save_facts("RED", 2, 15, 3 * 3600 + 42 * 60 + 9);
        let want: Vec<(&str, String)> = vec![("PLAYER", "RED".into()), ("BADGES", "2".into()), ("POKéDEX", "15".into()), ("TIME", "3:42".into())];
        assert_eq!(f, want);
    }

    /// V3 test 6 (V3-7, V3-3, V3-10, V3-14): A on SAVE's menu writes an empty save at once, asks FireRed's two
    /// questions for this game's own (YES highlighted), and V3-3's, V3-10's or V3-14's for another game's, an
    /// unreadable or a newer version's save (NO highlighted); B is back with nothing chosen.
    #[test]
    fn save_s_menu_asks_what_each_save_needs() {
        use super::super::files::{Card, Summary};
        let game = Summary { place: "Route 4".into(), saved_at: 0, play_seconds: 72 * 60, badges: 1, pokedex: 9, team: vec![1], trainer_id: 5, player: "RED".into() };
        assert_eq!(pick(2, &Card::Empty, false), Pick::SaveNow);
        assert_eq!(pick(2, &Card::Game(game.clone()), true), Pick::Ask(SaveAsk::Firered(2)));
        assert_eq!(pick(2, &Card::Game(game.clone()), false), Pick::Ask(SaveAsk::Other(2, "(RED, ROUTE 4, 1:12)".into())));
        assert_eq!(pick(2, &Card::Damaged(game.clone()), false), Pick::Ask(SaveAsk::Other(2, "(RED, ROUTE 4, 1:12)".into())));
        assert_eq!(pick(3, &Card::Unreadable, false), Pick::Ask(SaveAsk::Unreadable(3)));
        assert_eq!(pick(3, &Card::Newer, false), Pick::Ask(SaveAsk::Newer(3)));
        assert_eq!(SaveAsk::Newer(2).question(), "SAVE 2 was made by a newer version of the game. Save over it? It cannot be brought back.");
        assert!(!SaveAsk::Newer(2).starts_on_yes() && SaveAsk::Newer(2).after_yes(true).is_none(), "V3-14: NO first, YES saves");
        assert_eq!(SaveAsk::Other(2, "(RED, ROUTE 4, 1:12)".into()).question(), "SAVE 2 holds another game (RED, ROUTE 4, 1:12). Save over it? It cannot be brought back.");
        assert_eq!(SaveAsk::Unreadable(2).question(), "SAVE 2 can't be read. Save over it? It cannot be brought back.");
        assert_eq!(SaveAsk::Firered(1).question(), SAVE_QUESTION);
        assert!(SaveAsk::Firered(1).starts_on_yes() && SaveAsk::Overwrite(1).starts_on_yes());
        assert!(!SaveAsk::Other(1, String::new()).starts_on_yes() && !SaveAsk::Unreadable(1).starts_on_yes(), "NO highlighted where a game is lost");
        assert_eq!(SaveAsk::Firered(1).after_yes(true), Some(SaveAsk::Overwrite(1)));
        assert_eq!(SaveAsk::Firered(0).after_yes(false), None, "a test run's empty file: no overwrite question");
        assert_eq!(SaveAsk::Overwrite(1).after_yes(true), None);
        assert_eq!(SaveAsk::Other(2, String::new()).after_yes(true), None);
        // Up and down wrap over the three; A chooses; B goes back.
        assert_eq!(pick_press(1, Press::Up), (3, None));
        assert_eq!(pick_press(3, Press::Down), (1, None));
        assert_eq!(pick_press(2, Press::Choose), (2, Some(true)));
        assert_eq!(pick_press(2, Press::Back), (2, Some(false)));
        // It opens on this game's own (CURRENT), else on the proposed one.
        assert_eq!(first_pick(Some(3), Some(1)), 3);
        assert_eq!(first_pick(None, Some(2)), 2);
        // The cards: CURRENT on the game's own, FireRed's facts, "No save", or what it is (no AUTOSAVE, V3-9).
        assert_eq!(save_card(1, &Card::Game(game.clone()), true), ("SAVE 1  ·  CURRENT".into(), "ROUTE 4".into(), "RED  ·  BADGES 1  ·  POKéDEX 9  ·  1:12".into()));
        assert_eq!(save_card(2, &Card::Empty, false), ("SAVE 2".into(), String::new(), "No save".into()));
        assert_eq!(save_card(3, &Card::Unreadable, false).2, "This save can't be read.");
    }

    /// V3-8: F5 writes the game's own save at once; a new game (no save of its own yet) opens SAVE's menu; once
    /// saved, F5 writes at once again.
    #[test]
    fn f5_saves_this_game_s_own_save_or_opens_the_menu() {
        use super::super::files::{Slot, path};
        let world = firered_native_prototype::World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        let base = firered_native_prototype::TestPath::new(format!("fr3d-f5-{}", firered_native_prototype::test_run_id()));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(&base).unwrap();
        let mut game = firered_native_prototype::Game::new(&world, "pallet");
        let mut session = persistence::Session::new_game(path(&base, Slot::Manual(1)), &mut game, &world);
        assert!(!quick_save_direct(&session), "no save of its own yet: the menu");
        let mut menu = StartMenu::default();
        menu.open_save(&session);
        assert_eq!((menu.picking, menu.asking), (Some(1), None), "SAVE's menu, on the proposed save");
        session.save_now(&game).unwrap();
        assert!(quick_save_direct(&session), "its own save now: at once");
        menu.open_save(&session);
        assert_eq!(menu.picking, Some(1), "CURRENT is highlighted");
        let _ = std::fs::remove_dir_all(&base);
    }

    /// Review F1: a game loaded from the AUTOSAVE does not own the SAVE the autosave names once another game has been
    /// saved there: SAVE's menu asks V3-3's question and F5 opens the menu. Review N1: a SAVE holding an older save of
    /// this same game is this game's (FireRed's questions).
    #[test]
    fn the_autosave_s_save_is_its_own_only_while_it_holds_that_game() {
        use super::super::files::{Card, Slot, card, path};
        let world = firered_native_prototype::World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        let base = firered_native_prototype::TestPath::new(format!("fr3d-autosave-own-{}", firered_native_prototype::test_run_id()));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(&base).unwrap();
        // Game A: saved in SAVE 1 and SAVE 2 (one playthrough), then an autosave that remembers SAVE 1.
        let mut a = firered_native_prototype::Game::new(&world, "pallet");
        let mut game_a = persistence::Session::open_with_seed(path(&base, Slot::Manual(2)), true, &mut a, &world, 11);
        game_a.save_now(&a).unwrap();
        game_a.choose_manual(1);
        game_a.save_now(&a).unwrap();
        game_a.autosave = true;
        game_a.save_recovery(&a).unwrap();
        // Loaded from the AUTOSAVE: SAVE 1 is its own; SAVE 2, an older save of the same game, is this game's too.
        let mut g = firered_native_prototype::Game::new(&world, "pallet");
        let loaded = persistence::Session::open_from_autosave(&path(&base, Slot::Manual(1)), &mut g, &world);
        assert!(loaded.is_own(1) && quick_save_direct(&loaded));
        let two = card(&base, Slot::Manual(2), &world);
        assert_eq!(pick(2, &two, holds_this_game(&loaded, 2, &two)), Pick::Ask(SaveAsk::Firered(2)), "N1: not \"another game\"");
        // Saved there: the older save of the same game keeps its previous file (nothing of another game is in it).
        let mut loaded = loaded;
        loaded.choose_manual(2);
        loaded.save_now(&g).unwrap();
        assert!(super::super::files::previous(&base, Slot::Manual(2)).unwrap().exists(), "N1: the previous file stays");
        // Game B (a new game) saved over SAVE 1 since: loading A's AUTOSAVE again owns nothing.
        let mut b = firered_native_prototype::Game::new(&world, "pallet");
        let mut game_b = persistence::Session::new_game(path(&base, Slot::Manual(1)), &mut b, &world);
        game_b.save_now(&b).unwrap();
        let mut g = firered_native_prototype::Game::new(&world, "pallet");
        let loaded = persistence::Session::open_from_autosave(&path(&base, Slot::Manual(1)), &mut g, &world);
        assert!(!loaded.is_own(1) && !quick_save_direct(&loaded), "F1: F5 opens SAVE's menu");
        let one = card(&base, Slot::Manual(1), &world);
        assert!(matches!(&one, Card::Game(_)));
        assert!(matches!(pick(1, &one, holds_this_game(&loaded, 1, &one)), Pick::Ask(SaveAsk::Other(1, _))), "F1: V3-3's question");
        let _ = std::fs::remove_dir_all(&base);
    }

    /// BL-3060 (D-178): EXIT asks; A takes the highlighted answer, B is CANCEL, up and down wrap.
    #[test]
    fn exit_asks_title_quit_or_cancel() {
        let e = entries(true);
        // (changed on purpose with the HELP row: it sits before EXIT, so EXIT is the row after it)
        assert_eq!(press(&e, 6, Press::Choose), (6, Action::Open(Entry::Exit)), "EXIT asks instead of closing");
        assert_eq!(press(&e, 6, Press::Back), (6, Action::Close), "B still just closes the menu");
        assert_eq!(leave_press(0, Press::Choose), (0, Some(Leave::Title)));
        assert_eq!(leave_press(0, Press::Down), (1, None));
        assert_eq!(leave_press(1, Press::Choose), (1, Some(Leave::Quit)));
        assert_eq!(leave_press(2, Press::Choose), (2, Some(Leave::Stay)));
        assert_eq!(leave_press(0, Press::Up), (2, None));
        assert_eq!(leave_press(1, Press::Back), (1, Some(Leave::Stay)));
    }

    /// The HELP row closes the menu and asks for the help window; while that is up the field stands still, and HELP sits last before EXIT as in the help design.
    #[test]
    fn the_help_row_asks_for_the_help_and_the_field_waits_while_it_is_up() {
        let list = entries(true);
        assert_eq!(list[list.len() - 2], Entry::Help);
        assert_eq!(Entry::Help.label(), "HELP");
        let mut m = StartMenu::default();
        assert!(!m.blocks_field());
        m.help_showing = true;
        assert!(m.blocks_field());
    }

    #[test]
    fn entries_appear_in_firered_order_once_earned() {
        // BL-2871 test 2: no POKéMON before a team.
        assert_eq!(entries(false), vec![Entry::Bag, Entry::Player, Entry::Save, Entry::Option, Entry::Help, Entry::Exit]);
        assert_eq!(entries(true), vec![Entry::Pokemon, Entry::Bag, Entry::Player, Entry::Save, Entry::Option, Entry::Help, Entry::Exit]);
    }

    #[test]
    fn the_navigation_table_moves_wraps_opens_and_goes_back() {
        // BL-2871 test 1: every press leads where the design says; back always closes.
        let e = entries(true);
        assert_eq!(press(&e, 0, Press::Up), (6, Action::Stay));
        assert_eq!(press(&e, 6, Press::Down), (0, Action::Stay));
        assert_eq!(press(&e, 0, Press::Choose), (0, Action::Open(Entry::Pokemon)));
        assert_eq!(press(&e, 1, Press::Choose), (1, Action::Open(Entry::Bag)));
        assert_eq!(press(&e, 2, Press::Choose), (2, Action::Open(Entry::Player)));
        assert_eq!(press(&e, 3, Press::Choose), (3, Action::Open(Entry::Save)));
        assert_eq!(press(&e, 4, Press::Choose), (4, Action::Open(Entry::Option)));
        assert_eq!(press(&e, 5, Press::Choose), (5, Action::Open(Entry::Help)));
        assert_eq!(press(&e, 6, Press::Choose), (6, Action::Open(Entry::Exit)));
        for c in 0..e.len() {
            assert_eq!(press(&e, c, Press::Back), (c, Action::Close));
            assert_eq!(press(&e, c, Press::PartyOrder), (c, Action::Open(Entry::Pokemon)));
        }
        // POKéDEX first, once the player has it (FireRed's order).
        assert_eq!(menu_entries(true, true)[..2], [Entry::Pokedex, Entry::Pokemon]);
        assert_eq!(menu_entries(true, false)[0], Entry::Pokemon);
        // Without a team, party order does nothing.
        let none = entries(false);
        assert_eq!(press(&none, 0, Press::PartyOrder), (0, Action::Stay));
    }

    #[test]
    fn every_entry_has_firered_s_help_sentence_and_its_word() {
        for e in [Entry::Pokedex, Entry::Pokemon, Entry::Bag, Entry::Player, Entry::Save, Entry::Option, Entry::Help, Entry::Exit] {
            assert!(!e.help().is_empty() && !e.label().is_empty());
        }
        assert_eq!(Entry::Pokemon.help(), "Check and organize POKéMON that are traveling with you in your party.");
        assert_eq!(play_clock(3 * 3600 + 42 * 60 + 17), "3:42");
        assert_eq!(play_clock(59), "0:00");
    }

    #[test]
    fn save_asks_first_yes_saves_no_and_b_go_back() {
        let list = entries(true);
        let save = list.iter().position(|e| *e == Entry::Save).unwrap();
        assert_eq!(press(&list, save, Press::Choose), (save, Action::Open(Entry::Save)));
        // YES is highlighted first; moving toggles; A answers what is highlighted.
        assert_eq!(ask(true, Press::Choose), (true, Some(true)));
        assert_eq!(ask(true, Press::Down), (false, None));
        assert_eq!(ask(false, Press::Up), (true, None));
        assert_eq!(ask(false, Press::Choose), (false, Some(false)));
        // B never saves.
        assert_eq!(ask(true, Press::Back), (true, Some(false)));
        // BL-2862: with a save, YES first asks FireRed's overwrite question; a first save goes straight on.
        assert_eq!(SaveAsk::Firered(0).after_yes(true), Some(SaveAsk::Overwrite(0)));
        assert_eq!(SaveAsk::Overwrite(0).after_yes(true), None);
        assert_eq!(SaveAsk::Firered(0).after_yes(false), None);
        // On the keyboard Enter answers what is highlighted, as Space does; Esc is NO.
        assert_eq!(ask_key(KeyCode::Enter), Some(Press::Choose));
        assert_eq!(ask(true, ask_key(KeyCode::Enter).unwrap()), (true, Some(true)), "Enter on YES saves");
        assert_eq!(ask(false, ask_key(KeyCode::Enter).unwrap()), (false, Some(false)), "Enter on NO does not");
        assert_eq!(ask_key(KeyCode::Escape), Some(Press::Back));
        assert_eq!(ask_key(KeyCode::Backspace), Some(Press::Back), "the controller's Menu arrives as Backspace");
        assert_eq!(ask(true, Press::PartyOrder), (true, None));
    }

    #[test]
    fn a_card_s_gender_follows_the_kind_s_ratio_and_the_personality() {
        let data = firered_native_prototype::core::Data::source();
        let mut rng = firered_native_prototype::core::Rng { state: 1, calls: 0 };
        let mut mon = |kind: &str, personality: u32| {
            let id = data.id(kind).unwrap();
            firered_native_prototype::core::Pokemon::create(&data, &mut rng, id, 5, 0, Some(personality), firered_native_prototype::core::OtId::Player, 1).unwrap()
        };
        // Bulbasaur: 12.5% female (ratio 31): female below 31, male from 31.
        assert_eq!(gender(&data, &mon("SPECIES_BULBASAUR", 0x10)), Some(parts::Gender::Female));
        assert_eq!(gender(&data, &mon("SPECIES_BULBASAUR", 0x1F)), Some(parts::Gender::Male));
        assert_eq!(gender(&data, &mon("SPECIES_NIDORAN_F", 0xFF)), Some(parts::Gender::Female));
        assert_eq!(gender(&data, &mon("SPECIES_NIDORAN_M", 0x00)), Some(parts::Gender::Male));
        assert_eq!(gender(&data, &mon("SPECIES_MAGNEMITE", 0x40)), None);
    }
}

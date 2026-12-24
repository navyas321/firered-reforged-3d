//! The launcher (BL-3014 step T2, design LAUNCHER-title-and-files.md version 2, D-128): the first screen.
//! The game's name, the world behind it, and a column of entries, each shown only when it applies:
//! CONTINUE (the newest of the four saves, whichever kind, and which one it is), LOAD GAME (the picker: the
//! AUTOSAVE card, then SAVE 1 to SAVE 3, each with LOAD and DELETE, which deletes for good after its question:
//! version 3, D-281), NEW GAME (at once; one question when any save exists, V3-4 and V3-12), OPTION and QUIT. In the game, OPTION's RETURN TO TITLE comes back here
//! after FireRed's save question (H-13). Test runs never see it (H-15). The work that changes the game in
//! play is done by the field's input, which owns the world: this screen only asks for it (`pending`).
use super::files::{self, Card, Slot};
use super::start_menu::{Press, ask, ask_key};
use super::ui_icons::{Icon, Icons};
use super::ui_parts::{self as parts, DialogAnswer, Kit};
use super::ui_tokens::{self as t, Accent, Fonts};
use super::{Preferences, Simulation};
use bevy::prelude::*;
use std::path::PathBuf;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Entry {
    Continue,
    Load,
    New,
    /// Y-8 (0.10.0 S-3): a new game without the story, as before 0.10.0 (the quick start's team, no story scripts).
    Option,
    Quit,
    /// Shown only when the last run did not end by itself (crash_log's running marker): saves nothing new, sends nothing by itself; it puts the crash
    /// log's newest entries on the clipboard and opens the project's report form, as the report screen's SEND IT does.
    ReportProblem,
}

impl Entry {
    pub fn label(self) -> &'static str {
        match self {
            Entry::Continue => "CONTINUE",
            Entry::Load => "LOAD GAME",
            Entry::New => "NEW GAME",
            Entry::Option => "OPTION",
            Entry::Quit => "QUIT",
            Entry::ReportProblem => "REPORT A PROBLEM",
        }
    }
    fn icon(self) -> Icon {
        match self {
            Entry::Continue => Icon::Pokemon,
            Entry::Load => Icon::Save,
            Entry::New => Icon::Trainer,
            Entry::Option => Icon::Options,
            Entry::Quit => Icon::Exit,
            Entry::ReportProblem => Icon::Save,
        }
    }
    pub fn help(self) -> &'static str {
        match self {
            Entry::Continue => "Play on from your newest save.",
            Entry::Load => "Choose a save to play: the autosave or one of your three saves.",
            Entry::New => "Start the story from the beginning. Your saves are kept.",
            Entry::Option => "Settings for the whole game.",
            Entry::Quit => "Close the game.",
            Entry::ReportProblem => "The game closed unexpectedly last time. Opens the report page with what it kept filled in; you press Submit there.",
        }
    }
}

/// The entries that apply (H-2): CONTINUE only when a save holds a game; LOAD GAME when any save file is there
/// (the picker also reaches an unreadable or a newer version's save, to delete it).
pub(super) fn entries(newest: Option<Slot>, any_file: bool) -> Vec<Entry> {
    let mut out = Vec::new();
    if newest.is_some() {
        out.push(Entry::Continue);
    }
    if newest.is_some() || any_file {
        out.push(Entry::Load);
    }
    out.extend([Entry::New, Entry::Option, Entry::Quit]);
    out
}

/// What the screen asks the field's input to do.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Act {
    /// CONTINUE or LOAD: play this save.
    Load(Slot),
    /// NEW GAME (always the story).
    New,
    Quit,
    /// RETURN TO TITLE, saving first (YES) or not (NO).
    Title { save: bool },
    /// QUIT THE GAME from EXIT (BL-3060), saving first (YES) or not (NO).
    Leave { save: bool },
}

/// A card's panel buttons (design section 3, LOAD GAME).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum CardButton {
    Load,
    Remove,
    Cancel,
}

impl CardButton {
    fn label(self) -> &'static str {
        match self {
            CardButton::Load => "LOAD",
            CardButton::Remove => "DELETE",
            CardButton::Cancel => "CANCEL",
        }
    }
}

/// The buttons a card offers (V3-2, V3-5, V3-11): a game (or a damaged one loaded from its previous file) loads
/// and can be deleted; a save that can't be read and a newer version's save can only be deleted; an empty card
/// offers nothing but CANCEL.
pub(super) fn card_buttons(card: &Card) -> Vec<CardButton> {
    use CardButton::*;
    match card {
        Card::Game(_) | Card::Damaged(_) => vec![Load, Remove, Cancel],
        Card::Unreadable | Card::Newer => vec![Remove, Cancel],
        Card::NeedsNewMaps => vec![Cancel],
        Card::Empty => vec![Cancel],
    }
}

/// A save the delete key (and DELETE) deletes for good after its question: any save but an empty card.
pub(super) fn deletable(card: &Card) -> bool {
    card_buttons(card).contains(&CardButton::Remove)
}

/// The one line a card's state says (section 3).
pub(super) fn card_line(card: &Card) -> Option<&'static str> {
    match card {
        Card::Empty => Some("No save here yet."),
        Card::Unreadable => Some("This save can't be read."),
        Card::Newer => Some("Made by a newer version of the game."),
        Card::NeedsNewMaps => Some("This save needs the new maps. Run Setup again."),
        Card::Damaged(_) => Some(super::persistence::DAMAGED_LINE),
        Card::Game(_) => None,
    }
}

/// What a YES / NO question on the launcher is about.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum Ask {
    NewGame,
    /// V3-4: NEW GAME when the AUTOSAVE holds another game that no SAVE has (its facts); this question takes
    /// NEW GAME's own one's place (V3-12).
    NewGameOverAutosave(String),
    /// DELETE on a save (V3-2), for good; `true` for a newer version's save (V3-11).
    Remove(Slot, bool),
    /// In the game: FireRed's save question before the title (H-13).
    Title,
    /// In the game: FireRed's save question before QUIT THE GAME (BL-3060).
    Quit,
    /// In the game, while a script runs (OPTION stays open then): the game cannot be saved in the middle of a script
    /// (field_screen::may_save), so the title asks plainly, with NO first, and the last good save stays.
    TitleUnsaved,
}

impl Ask {
    fn question(&self) -> String {
        match self {
            Ask::NewGame => NEW_GAME_QUESTION.into(),
            Ask::NewGameOverAutosave(facts) => {
                format!("Your AUTOSAVE holds another game {facts} that no SAVE has. Start a new game? Its AUTOSAVE will be replaced.")
            }
            Ask::Remove(slot, false) => format!("Delete {}? It cannot be brought back.", slot.name()),
            Ask::Remove(slot, true) => {
                format!("{} was made by a newer version of the game. Delete it? It cannot be brought back.", slot.name())
            }
            Ask::Title | Ask::Quit => super::start_menu::SAVE_QUESTION.into(),
            Ask::TitleUnsaved => "Go back to the title? Progress since the last save in this scene is not kept.".into(),
        }
    }
}

/// Up and down wrap around a column of `n`.
fn step(cursor: usize, n: usize, p: Press) -> usize {
    let n = n.max(1);
    match p {
        Press::Up => (cursor + n - 1) % n,
        Press::Down => (cursor + 1) % n,
        _ => cursor.min(n - 1),
    }
}

/// The keyboard on the launcher: arrows or W / S move, Space or Enter chooses (Menu on a controller arrives
/// as Enter: "press start"), Esc, Backspace or Shift go back, Delete (X on a controller) deletes on LOAD GAME
/// (H-18; it arrives as `PartyOrder`, the menus' X).
fn key(k: KeyCode) -> Option<Press> {
    match k {
        KeyCode::Delete => Some(Press::PartyOrder),
        KeyCode::ArrowUp | KeyCode::KeyW => Some(Press::Up),
        KeyCode::ArrowDown | KeyCode::KeyS => Some(Press::Down),
        KeyCode::Space | KeyCode::Enter => Some(Press::Choose),
        KeyCode::Escape | KeyCode::Backspace | KeyCode::ShiftLeft => Some(Press::Back),
        _ => None,
    }
}

/// How much wider the picker's column is than the entries' (px at 1280x720).
const PICKER_EXTRA: f32 = 110.;

/// The one line the launcher says after a run that did not end by itself.
pub(super) const CLOSED_LINE: &str = "The game closed unexpectedly last time. REPORT A PROBLEM opens a report of it.";

/// The entries on show: those that apply, and REPORT A PROBLEM before OPTION after a run that did not end by itself.
fn shown(l: &Launcher) -> Vec<Entry> {
    let mut list = entries(l.newest, l.any_file);
    if l.crash_dir.is_some() {
        let at = list.iter().position(|e| *e == Entry::Option).unwrap_or(list.len());
        list.insert(at, Entry::ReportProblem);
    }
    list
}

/// NEW GAME's one question when any save exists (section 3).
pub(super) const NEW_GAME_QUESTION: &str = "Start a new game? Your saves are kept.";

/// What a mouse is over on the launcher (H-14): an entry, a card or a card's button.
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Hit {
    Entry(usize),
    Card(usize),
    Button(usize),
}

/// Which page of the launcher is up.
#[derive(Clone, Debug, Default, PartialEq)]
enum Page {
    #[default]
    Entries,
    Cards,
    /// A card's panel buttons, with the highlighted one.
    Buttons(usize),
}

#[derive(Resource, Default)]
pub(super) struct Launcher {
    pub open: bool,
    /// The folder the saves are in.
    pub base: PathBuf,
    /// The four cards, in the picker's order (`Slot::ALL`).
    pub cards: Vec<Card>,
    /// CONTINUE's save.
    pub newest: Option<Slot>,
    any_file: bool,
    cursor: usize,
    page: Page,
    card_cursor: usize,
    /// A YES / NO question, with YES (true) or NO highlighted.
    question: Option<(Ask, bool)>,
    line: Option<String>,
    /// Asked of the field's input, which does it and closes (or opens) the launcher.
    pub pending: Option<Act>,
    /// OPTION was opened from here: the launcher comes back when it closes.
    from_option: bool,
    /// Opened or closed this frame: the key that did it must not also act on the field.
    pub just_changed: bool,
    /// A left click this frame, on what the mouse is over (chosen as A would).
    click: bool,
    /// The title's first press has been made (title_screen.c 708: A or START plays TITLE_SPECIES's cry once); `cry_due`: it is to sound now.
    cried: bool,
    cry_due: bool,
    root: Option<Entity>,
    drawn: Option<String>,
    /// The game's folder, when the last run did not end by itself: REPORT A PROBLEM is offered until it is pressed.
    crash_dir: Option<PathBuf>,
    /// The addresses REPORT A PROBLEM opened in a test run, where no browser is ever opened.
    pub sent: Vec<String>,
    /// The intro film is playing (intro_film_play.rs).
    film: bool,
}

impl Launcher {
    /// The first page, with no question up: what the intro film may come back over.
    pub fn on_entries(&self) -> bool {
        self.open && self.page == Page::Entries && self.question.is_none()
    }
    /// The intro film is over the screen: the launcher stays made, hidden, and takes no input.
    pub fn film_on(&mut self) {
        self.film = true;
    }
    /// The press that ended the film must not also act on the title.
    pub fn film_over(&mut self) {
        self.film = false;
        self.just_changed = true;
        self.click = false;
    }
    /// What the launcher has selected, for the cursor sound.
    pub fn selection(&self) -> String {
        format!("{}/{:?}/{}/{:?}", self.cursor, self.page, self.card_cursor, self.question)
    }
    /// Opens with every save's card read again; CONTINUE highlighted when it applies (H-1).
    pub fn open_on(&mut self, base: PathBuf, world: &firered_native_prototype::World) {
        self.base = base;
        self.refresh(world);
        self.open = true;
        self.just_changed = true;
        self.cried = false;
        self.cursor = 0;
        self.page = Page::Entries;
        self.question = None;
        self.line = None;
        self.pending = None;
        // D-281 / owner 2026-12-04 (review row 51): the folder `old saves` is deleted by the game, once, silently,
        // and logged. The saves and their previous files are never touched.
        match files::delete_old_saves(&self.base) {
            Ok(0) => {}
            Ok(n) => eprintln!("deleted old saves deleted ({n} old copies)"),
            Err(e) => eprintln!("{e}"),
        }
    }
    /// The last run did not end by itself (a stack overflow, an abort, a kill, a power loss): one line says so, and REPORT A PROBLEM is offered.
    pub fn closed_unexpectedly(&mut self, game_folder: PathBuf) {
        self.crash_dir = Some(game_folder);
        self.line = Some(CLOSED_LINE.to_string());
    }
    /// The report smoke: the cursor on REPORT A PROBLEM; false when the entry is not shown.
    pub(super) fn select_report(&mut self) -> bool {
        match shown(self).iter().position(|e| *e == Entry::ReportProblem) {
            Some(i) => {
                self.cursor = i;
                true
            }
            None => false,
        }
    }
    /// Reads every card again (after DELETE).
    fn refresh(&mut self, world: &firered_native_prototype::World) {
        self.cards = Slot::ALL.iter().map(|s| files::card(&self.base, *s, world)).collect();
        self.newest = files::newest(&self.base, world);
        self.any_file = Slot::ALL.iter().any(|s| files::path(&self.base, *s).exists());
    }
    /// The launcher's drawn screen, for the smoke's fit check.
    pub fn root(&self) -> Option<Entity> {
        self.root
    }
    pub fn blocks_field(&self) -> bool {
        self.open || self.just_changed || self.question.as_ref().is_some_and(|(a, _)| matches!(a, Ask::Title | Ask::Quit | Ask::TitleUnsaved))
    }
    /// A YES / NO question is up (the controller answers it as SAVE's).
    pub fn asking(&self) -> bool {
        self.question.is_some()
    }
    /// RETURN TO TITLE from OPTION, in the game: FireRed's save question first.
    /// `may_save`: false while a script runs, when the game cannot be saved (field_screen::may_save).
    pub fn ask_return(&mut self, may_save: bool) {
        self.question = Some(if may_save { (Ask::Title, true) } else { (Ask::TitleUnsaved, false) });
        self.just_changed = true;
    }
    /// QUIT THE GAME from EXIT (BL-3060): FireRed's save question first, then the game closes.
    pub fn ask_quit(&mut self) {
        self.question = Some((Ask::Quit, true));
        self.just_changed = true;
    }
    /// QUIT THE GAME from EXIT, by one rule: FireRed's save question when `ask`, else the game closes as NO answers it
    /// (the game was saved a minute ago, or nothing has changed since: `Session::quit_question_needed`).
    pub fn quit(&mut self, ask: bool) {
        if ask {
            self.ask_quit();
        } else {
            self.pending = Some(Act::Leave { save: false });
        }
    }
    /// The highlighted card in the picker (the smoke walks to a card by it).
    pub fn card_cursor(&self) -> usize {
        self.card_cursor
    }
    fn card(&self, slot: Slot) -> Option<&Card> {
        Slot::ALL.iter().position(|s| *s == slot).and_then(|i| self.cards.get(i))
    }
}

/// The mouse on the launcher (H-14): moving it over an entry, card, button, copy or answer highlights it; a
/// left click chooses it as A would (`controls` reads the click); a right click goes back as B. A mouse that
/// has not moved never takes the highlight back from the keys (the page is drawn again after each key).
pub(super) fn mouse(
    hits: Query<(&Interaction, &Hit), Changed<Interaction>>,
    answers: Query<(&Interaction, &DialogAnswer), Changed<Interaction>>,
    mut moved: MessageReader<bevy::window::CursorMoved>,
    mut launcher: ResMut<Launcher>,
    gate: Option<Res<super::title_gate::TitleGate>>,
) {
    let l = &mut *launcher;
    let moving = moved.read().count() > 0;
    // Nothing is chosen, or kept, while the loading screen is up (title_gate.rs, ST-3) or the intro film plays.
    if l.film || !super::title_gate::allows(gate.as_deref()) {
        l.click = false;
        return;
    }
    for (interaction, answer) in &answers {
        if *interaction == Interaction::None || (*interaction == Interaction::Hovered && !moving) {
            continue;
        }
        if let Some((_, yes)) = l.question.as_mut() {
            *yes = answer.0;
            l.click |= *interaction == Interaction::Pressed;
        }
    }
    if l.question.is_some() || !l.open {
        return;
    }
    for (interaction, hit) in &hits {
        if *interaction == Interaction::None || (*interaction == Interaction::Hovered && !moving) {
            continue;
        }
        let over = match (*hit, &mut l.page) {
            (Hit::Entry(i), Page::Entries) => {
                l.cursor = i;
                true
            }
            (Hit::Card(i), Page::Cards) => {
                l.card_cursor = i;
                true
            }
            (Hit::Button(j), Page::Buttons(b)) => {
                *b = j;
                true
            }
            // A card clicked while its buttons are open: that card's buttons instead.
            (Hit::Card(i), Page::Buttons(_)) => {
                l.card_cursor = i;
                l.page = Page::Cards;
                true
            }
            _ => false,
        };
        l.click |= over && *interaction == Interaction::Pressed;
    }
}

/// Moves the cursor, opens the picker's pages, asks, and hands the choice to the field's input.
/// The title's press (title_screen.c: A or START in the title's run scene): the first press on the title that takes the confirm keys or a click, none while a
/// question is up, once.
pub(super) fn title_press(cried: bool, asking: bool, confirm_key: bool, clicked: bool) -> bool {
    !cried && !asking && (confirm_key || clicked)
}

/// The cry FireRed plays on that press: CHARIZARD's (TITLE_SPECIES), as the player's first press leaves the cover.
pub(super) fn title_cry(
    mut launcher: ResMut<Launcher>,
    mut sound: Option<ResMut<super::sound_device::SoundPlayer>>,
    session: Option<Res<super::persistence::Session>>,
) {
    if !std::mem::take(&mut launcher.cry_due) {
        return;
    }
    if let (Some(sound), Some(session)) = (sound.as_mut(), session) {
        if let Some(species) = session.data.ids.get("SPECIES_CHARIZARD") {
            sound.sounds.cry(*species, firered_native_prototype::sound::CryMode::Normal, 0);
        }
    }
}

pub(super) fn controls(
    keys: Res<ButtonInput<KeyCode>>,
    buttons: Res<ButtonInput<MouseButton>>,
    mut launcher: ResMut<Launcher>,
    mut p: ResMut<Preferences>,
    s: Res<Simulation>,
    gate: Option<Res<super::title_gate::TitleGate>>,
) {
    let l = &mut *launcher;
    let clicked = std::mem::take(&mut l.click);
    // A key pressed while the loading screen is up does nothing and is not kept (title_gate.rs, ST-3).
    if l.film || !super::title_gate::allows(gate.as_deref()) {
        return;
    }
    let right = buttons.just_pressed(MouseButton::Right);
    let fresh = l.just_changed;
    l.just_changed = false;
    if l.from_option && !p.menu {
        l.from_option = false;
        l.open = true;
        l.just_changed = true;
        return;
    }
    // The key that opened a question or a page must not also answer it.
    if l.pending.is_some() || fresh {
        return;
    }
    if title_press(l.cried, l.question.is_some(), keys.any_just_pressed([KeyCode::Space, KeyCode::Enter]), clicked) {
        l.cried = true;
        l.cry_due = true;
    }
    if let Some((what, yes)) = l.question.clone() {
        let press = if clicked { Some(Press::Choose) } else if right { Some(Press::Back) } else { keys.get_just_pressed().find_map(|k| ask_key(*k)) };
        if let Some(pr) = press {
            let (yes, answer) = ask(yes, pr);
            l.question = Some((what.clone(), yes));
            let back = matches!(pr, Press::Back);
            match (what, answer) {
                // FireRed's save question: YES saves, NO does not, and B is NO (as on SAVE's own question): before the
                // title it goes to the title without saving (CANCEL on EXIT's question is the way back to the game).
                // Before QUIT THE GAME and the unsaved question, B stays in the game (closing the game on B would lose play).
                // The B that closes a question must not also reach the field (where Esc with nothing open quits).
                (Ask::Quit | Ask::TitleUnsaved, Some(_)) if back => {
                    l.question = None;
                    l.just_changed = true;
                }
                (Ask::TitleUnsaved, Some(go)) => {
                    l.question = None;
                    if go {
                        l.pending = Some(Act::Title { save: false });
                    } else {
                        l.just_changed = true;
                    }
                }
                (Ask::Title, Some(save)) => {
                    l.question = None;
                    l.pending = Some(Act::Title { save });
                }
                (Ask::Quit, Some(save)) => {
                    l.question = None;
                    l.pending = Some(Act::Leave { save });
                }
                (Ask::NewGame | Ask::NewGameOverAutosave(_), Some(true)) => {
                    l.question = None;
                    l.pending = Some(Act::New);
                }
                (Ask::Remove(slot, _), Some(true)) => {
                    l.question = None;
                    if let Err(e) = files::delete(&l.base, slot) {
                        l.line = Some(e);
                    }
                    l.refresh(&s.world);
                    l.page = Page::Cards;
                }
                (_, Some(false)) => l.question = None,
                _ => {}
            }
        }
        return;
    }
    if !l.open {
        return;
    }
    let press = if clicked { Some(Press::Choose) } else if right { Some(Press::Back) } else { keys.get_just_pressed().find_map(|k| key(*k)) };
    let Some(pr) = press else { return };
    l.line = None;
    let slot = Slot::ALL[l.card_cursor];
    match l.page.clone() {
        Page::Cards => match pr {
            Press::Back => l.page = Page::Entries,
            Press::Choose => l.page = Page::Buttons(0),
            // Delete (X): straight to DELETE's question, NO highlighted; nothing on an empty card.
            Press::PartyOrder if deletable(&l.cards[l.card_cursor]) => {
                l.question = Some((remove_question(slot, &l.cards[l.card_cursor]), false));
            }
            Press::PartyOrder => {}
            _ => l.card_cursor = step(l.card_cursor, Slot::ALL.len(), pr),
        },
        Page::Buttons(b) => {
            let buttons = card_buttons(&l.cards[l.card_cursor]);
            match pr {
                Press::Back => l.page = Page::Cards,
                Press::PartyOrder if deletable(&l.cards[l.card_cursor]) => {
                    l.question = Some((remove_question(slot, &l.cards[l.card_cursor]), false));
                }
                Press::PartyOrder => {}
                Press::Choose => match buttons.get(b) {
                    Some(CardButton::Load) => l.pending = Some(Act::Load(slot)),
                    Some(CardButton::Remove) => l.question = Some((remove_question(slot, &l.cards[l.card_cursor]), false)),
                    Some(CardButton::Cancel) | None => l.page = Page::Cards,
                },
                _ => l.page = Page::Buttons(step(b, buttons.len(), pr)),
            }
        }
        Page::Entries => {
            let list = shown(l);
            match pr {
                Press::Choose => match list.get(l.cursor.min(list.len() - 1)) {
                    Some(Entry::Continue) => l.pending = l.newest.map(Act::Load),
                    Some(Entry::Load) => {
                        l.page = Page::Cards;
                        l.card_cursor = l.newest.and_then(|n| Slot::ALL.iter().position(|s| *s == n)).unwrap_or(0);
                    }
                    // At once with no save; one question when any save exists (section 3): V3-4's when the
                    // AUTOSAVE holds a game no SAVE has, else NEW GAME's own (V3-12).
                    Some(Entry::New) => {
                        match files::autosave_only(&l.base, &s.world) {
                            Some(auto) => l.question = Some((Ask::NewGameOverAutosave(files::facts(&auto)), false)),
                            None if l.newest.is_none() => l.pending = Some(Act::New),
                            None => l.question = Some((Ask::NewGame, false)),
                        }
                    }
                    Some(Entry::Option) => {
                        l.open = false;
                        l.just_changed = true;
                        l.from_option = true;
                        p.menu = true;
                        p.reset_pending = false;
                    }
                    Some(Entry::Quit) => l.pending = Some(Act::Quit),
                    Some(Entry::ReportProblem) => {
                        if let Some(dir) = l.crash_dir.take() {
                            let mut opened = true;
                            if let Some((address, took)) = super::report::send_crash(&dir) {
                                opened = took;
                                l.sent.push(address);
                            }
                            l.line = Some(if opened { "IN YOUR BROWSER: PRESS SUBMIT. YOU NEED A GITHUB ACCOUNT." } else { "NO BROWSER OPENED. THE ADDRESS IS IN report-page.txt IN THE GAME'S FOLDER." }.to_string());
                        }
                    }
                    None => {}
                },
                Press::Back | Press::PartyOrder => {}
                _ => l.cursor = step(l.cursor, list.len(), pr),
            }
        }
    }
}

/// One card's row in the picker: the save's name, and its place or what it is (the rest is on the help line).
fn card_row(slot: Slot, card: &Card) -> (String, String) {
    let what = match card {
        // States are named in capitals, as FireRed names them (D-185).
        Card::Empty => "NO SAVE".to_string(),
        Card::Unreadable => "CAN'T BE READ".into(),
        Card::Newer => "NEWER VERSION".into(),
        Card::NeedsNewMaps => "NEEDS NEW MAPS".into(),
        Card::Game(s) | Card::Damaged(s) => short_place(&s.place),
    };
    (slot.name(), what)
}

/// The most letters a place takes in a picker row, so every row stays one line (Fable's review).
pub(super) const PLACE_MAX: usize = 17;

/// A place in capitals, cut after its last whole word that fits and ended with "..." when it is longer than
/// PLACE_MAX ("UNDERGROUND PATH NORTH ENTRANCE" is "UNDERGROUND..."); the help line has it in full.
pub(super) fn short_place(place: &str) -> String {
    let upper = place.to_uppercase();
    if upper.chars().count() <= PLACE_MAX {
        return upper;
    }
    let mut out = String::new();
    for word in upper.split(' ') {
        let next = if out.is_empty() { word.to_string() } else { format!("{out} {word}") };
        if next.chars().count() > PLACE_MAX - 3 {
            break;
        }
        out = next;
    }
    if out.is_empty() {
        out = upper.chars().take(PLACE_MAX - 3).collect();
    }
    format!("{out}...")
}

/// DELETE's question for a card (V3-2; a newer version's save says what it is, V3-11).
fn remove_question(slot: Slot, card: &Card) -> Ask {
    Ask::Remove(slot, matches!(card, Card::Newer))
}

/// Which save and when it was made ("SAVE 2, today at 03:40"); a save from before save times has none.
fn which(slot: Slot, saved_at: u64) -> String {
    if saved_at == 0 { slot.name() } else { format!("{}, {}", slot.name(), super::persistence::when(saved_at)) }
}

/// CONTINUE's line (H-4): which save, when, the place and time played.
pub(super) fn continue_line(slot: Slot, card: &Card) -> String {
    match card {
        Card::Game(s) => format!("{}  ·  {}  ·  {}", which(slot, s.saved_at), s.place.to_uppercase(), super::start_menu::play_clock(s.play_seconds)),
        _ => format!("{}  {}", slot.name(), card_row(slot, card).1),
    }
}

/// A card's full summary on the picker's help line: also badges and Pokédex.
pub(super) fn summary(slot: Slot, card: &Card) -> String {
    match card {
        Card::Game(s) => format!("{}  ·  BADGES {}  ·  POKéDEX {}", continue_line(slot, card), s.badges, s.pokedex),
        _ => format!("{}  {}", slot.name(), card_row(slot, card).1),
    }
}


/// Draws the launcher while it is open, and RETURN TO TITLE's question over the game.
pub(super) fn draw(mut c: Commands, mut launcher: ResMut<Launcher>, fonts: Option<Res<Fonts>>, icons: Option<Res<Icons>>, pad: Res<super::gamepad::Pad>) {
    let l = &mut *launcher;
    if !l.open && l.question.is_none() {
        if let Some(root) = l.root.take() {
            c.entity(root).despawn();
        }
        l.drawn = None;
        return;
    }
    let (Some(fonts), Some(icons)) = (fonts, icons) else { return };
    // The title is drawn under the cover while the gate is held (title_gate.rs, ST-2): what is warmed is what will be shown.
    let list = shown(&l);
    let cursor = l.cursor.min(list.len().saturating_sub(1));
    let pad_ui = pad.shows_pad();
    let state = format!("{} {} {cursor} {list:?} {:?} {} {:?} {:?} {pad_ui} {:?}", l.film, l.open, l.page, l.card_cursor, l.question, l.line, l.cards);
    if l.drawn.as_ref() == Some(&state) {
        return;
    }
    if let Some(root) = l.root.take() {
        c.entity(root).despawn();
    }
    l.drawn = Some(state);
    let kit = Kit { fonts: &fonts, icons: &icons, mock: false };
    use bevy::input::gamepad::GamepadButton as Gb;
    let back = l.page != Page::Entries || l.question.is_some();
    let mut prompts: Vec<(&str, &str)> = match (pad_ui, back) {
        (true, true) => vec![(pad.name(Gb::South), "OK"), (pad.name(Gb::East), "BACK")],
        (true, false) => vec![(pad.name(Gb::South), "OK")],
        (false, true) => vec![(super::prompt_keys::OK, "OK"), (super::prompt_keys::BACK, "BACK")],
        (false, false) => vec![(super::prompt_keys::OK, "OK")],
    };
    // The delete key, where it does something (H-18).
    let delete_here = l.question.is_none()
        && match &l.page {
            Page::Cards | Page::Buttons(_) => l.cards.get(l.card_cursor).is_some_and(deletable),
            Page::Entries => false,
        };
    if delete_here {
        prompts.insert(1, (if pad_ui { pad.name(Gb::West) } else { "Del" }, "DELETE"));
    }
    let slot = Slot::ALL[l.card_cursor];
    let help = match (&l.line, &l.page) {
        (Some(line), _) => line.clone(),
        (None, Page::Entries) => list.get(cursor).map_or_else(String::new, |e| e.help().to_string()),
        (None, _) => card_line(&l.cards[l.card_cursor]).map_or_else(|| summary(slot, &l.cards[l.card_cursor]), str::to_string),
    };
    let continue_text = l.newest.and_then(|n| l.card(n).map(|c| continue_line(n, c)));
    let open = l.open;
    // The picker's column is wider than the entries', so "AUTOSAVE" and a place fit on one line.
    let column_w = if l.page == Page::Entries { t::MENU_W } else { t::MENU_W + PICKER_EXTRA };
    let root = c
        .spawn((
            Node { position_type: PositionType::Absolute, width: percent(100.), height: percent(100.), ..default() },
            GlobalZIndex(t::MENU_Z),
        ))
        .with_children(|root| {
            if open {
                // A soft veil on the menu's side, fading to nothing, so the entries never sit on the bare scene.
                root.spawn((
                    Node { position_type: PositionType::Absolute, right: px(0.), top: px(0.), width: percent(60.), height: percent(100.), ..default() },
                    BackgroundGradient::from(LinearGradient::to_right(vec![
                        ColorStop::new(t::INK.with_alpha(0.), percent(0.)),
                        ColorStop::new(t::INK.with_alpha(0.55), percent(55.)),
                        ColorStop::new(t::INK.with_alpha(0.6), percent(100.)),
                    ])),
                ));
                // The game's name in the menus' lettering, with its version; the world shows on the left.
                root.spawn(Node { position_type: PositionType::Absolute, left: px(t::MARGIN), top: px(t::CHIP_TOP), flex_direction: FlexDirection::Column, row_gap: px(4.), ..default() })
                    .with_children(|x| {
                        x.spawn(kit.text(t::DETAIL_NAME, "FireRed Reforged 3D", t::PAPER));
                        x.spawn(kit.text(t::BODY_SMALL, format!("Version {}", env!("CARGO_PKG_VERSION")), t::PAPER));
                    });
                root.spawn(Node {
                    position_type: PositionType::Absolute,
                    right: px(t::MARGIN),
                    top: px(t::COLUMN_TOP),
                    width: px(column_w),
                    flex_direction: FlexDirection::Column,
                    row_gap: px(t::GAP_BUTTONS),
                    ..default()
                })
                .with_children(|m| match &l.page {
                    Page::Entries => {
                        for (i, e) in list.iter().enumerate() {
                            parts::menu_button_with(m, &kit, e.label(), e.icon(), Accent::Flame, i == cursor, Accent::Flame, (Button, Hit::Entry(i)));
                            if *e == Entry::Continue {
                                if let Some(line) = &continue_text {
                                    m.spawn(kit.text(t::BODY_SMALL, line.clone(), t::PAPER));
                                }
                            }
                        }
                    }
                    Page::Cards | Page::Buttons(_) => {
                        // The AUTOSAVE card, then the manual saves, under their headings, on paper (H-5).
                        parts::panel(m, Node { flex_direction: FlexDirection::Column, padding: UiRect::all(px(t::PANEL_PAD / 2.)), row_gap: px(6.), ..default() }, |list| {
                            for (i, s) in Slot::ALL.iter().enumerate() {
                                if i == 0 {
                                    list.spawn(kit.text(t::TAB, "AUTOSAVE", t::INK_SOFT));
                                } else if i == 1 {
                                    list.spawn(kit.text(t::TAB, "MANUAL SAVES", t::INK_SOFT));
                                }
                                let (name, place) = card_row(*s, &l.cards[i]);
                                parts::list_row_with(list, &kit, Icon::Save, &name, &place, i == l.card_cursor, Accent::Flame, column_w - t::PANEL_PAD, (Button, Hit::Card(i)));
                            }
                        });
                    }
                });
                // A card's buttons, in a column beside the cards (they never push the cards down).
                if let Page::Buttons(b) = &l.page {
                    root.spawn(Node {
                        position_type: PositionType::Absolute,
                        right: px(t::MARGIN + column_w + t::GAP_BUTTONS),
                        top: px(t::COLUMN_TOP),
                        width: px(t::BOX_ACTIONS_W),
                        flex_direction: FlexDirection::Column,
                        row_gap: px(t::GAP_PANEL_BUTTONS),
                        ..default()
                    })
                    .with_children(|col| {
                        for (j, button) in card_buttons(&l.cards[l.card_cursor]).iter().enumerate() {
                            parts::panel_button_with(col, &kit, button.label(), j == *b, Accent::Flame, (Button, Hit::Button(j)));
                        }
                    });
                }
                parts::help_line(root, &kit, &help);
                parts::prompt_bar(root, &kit, &prompts);
            }
            if let Some((what, yes)) = &l.question {
                root.spawn(Node {
                    position_type: PositionType::Absolute,
                    width: percent(100.),
                    height: percent(100.),
                    justify_content: JustifyContent::Center,
                    align_items: AlignItems::Center,
                    ..default()
                })
                .with_children(|q| match what {
                    _ => parts::dialog(q, &kit, &what.question(), *yes, None, Accent::Flame),
                });
            }
        })
        .id();
    if l.film {
        c.entity(root).try_insert(Visibility::Hidden);
    }
    l.root = Some(root);
}

#[cfg(test)]
mod tests {
    use bevy::prelude::*;

    /// The launcher with the film's driver ahead of its own input, as the game runs them.
    fn with_a_film() -> App {
        let world = firered_native_prototype::World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        let game = firered_native_prototype::Game::new(&world, "pallet");
        let mut app = App::new();
        app.insert_resource(super::super::Simulation {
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
        });
        app.insert_resource(super::super::Preferences::load(Default::default())).insert_resource(Time::<Real>::default());
        app.init_resource::<ButtonInput<KeyCode>>().init_resource::<ButtonInput<MouseButton>>().add_message::<bevy::window::CursorMoved>();
        app.insert_resource(super::Launcher { open: true, ..default() });
        app.insert_resource(super::super::intro_film_play::Film { allowed: true, ..default() });
        app.add_systems(Update, (super::super::intro_film_play::drive, super::controls).chain());
        app
    }
    /// A frame `seconds` after the one before it, with `key` newly down.
    fn frame(app: &mut App, seconds: f32, key: Option<KeyCode>) {
        app.world_mut().resource_mut::<Time<Real>>().advance_by(std::time::Duration::from_secs_f32(seconds));
        let mut keys = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
        keys.release_all();
        keys.clear();
        if let Some(key) = key {
            keys.press(key);
        }
        app.update();
    }
    fn playing(app: &App) -> bool {
        app.world().resource::<super::super::intro_film_play::Film>().frame().is_some()
    }

    #[test]
    fn the_press_that_skips_the_film_is_not_the_title_s_first_press() {
        let mut app = with_a_film();
        app.world_mut().resource_mut::<super::super::intro_film_play::Film>().pending = true;
        frame(&mut app, 0.016, None);
        assert!(playing(&app), "an install's first start");
        frame(&mut app, 0.016, Some(KeyCode::Space));
        assert!(!playing(&app), "any key skips");
        assert!(!app.world().resource::<super::Launcher>().cried, "and it is not the title's press");
        frame(&mut app, 0.016, None);
        frame(&mut app, 0.016, Some(KeyCode::Space));
        assert!(app.world().resource::<super::Launcher>().cried, "the next one is");
    }

    /// D-1669: any button skips it, a pad's too (not only the ones the pad's keys are made from).
    #[test]
    fn a_pad_button_skips_the_film() {
        let mut app = with_a_film();
        app.world_mut().resource_mut::<super::super::intro_film_play::Film>().pending = true;
        frame(&mut app, 0.016, None);
        let pad = app.world_mut().spawn(Gamepad::default()).id();
        app.world_mut().get_mut::<Gamepad>(pad).unwrap().digital_mut().press(GamepadButton::LeftTrigger);
        frame(&mut app, 0.016, None);
        assert!(!playing(&app));
    }

    #[test]
    fn the_launcher_takes_no_input_while_the_film_plays_and_the_film_comes_back_when_it_is_left_alone() {
        let mut app = with_a_film();
        frame(&mut app, 44., None);
        assert!(!playing(&app));
        frame(&mut app, 2., None);
        assert!(playing(&app), "45 seconds alone");
        let launcher = app.world().resource::<super::Launcher>().selection();
        frame(&mut app, 30., None);
        assert!(!playing(&app), "it ends by itself");
        assert_eq!(app.world().resource::<super::Launcher>().selection(), launcher);
        frame(&mut app, 44., None);
        assert!(!playing(&app), "the count starts again");
    }

    /// Audio census must-fix 8: the title's first press (a confirm key or a click, no question up) sounds the cry once; later presses and presses answering a question do not.
    #[test]
    fn the_title_cries_once_on_its_first_press() {
        assert!(super::title_press(false, false, true, false));
        assert!(super::title_press(false, false, false, true), "a click is a press");
        assert!(!super::title_press(true, false, true, false), "once");
        assert!(!super::title_press(false, true, true, false), "a key answering a question is not the title's press");
        assert!(!super::title_press(false, false, false, false), "no press");
    }

    /// D-185 (BL-3067): everything the player chooses or that names a state is in capitals, as FireRed has
    /// them (its é in POKéMON is FireRed's own); sentences stay in sentence case.
    #[test]
    fn choices_and_states_are_in_capitals() {
        let caps = |s: &str| !s.chars().any(|c| c.is_ascii_lowercase());
        let mut labels: Vec<String> = [Entry::Continue, Entry::Load, Entry::New, Entry::Option, Entry::Quit, Entry::ReportProblem].iter().map(|e| e.label().to_string()).collect();
        labels.extend([CardButton::Load, CardButton::Remove, CardButton::Cancel].iter().map(|b| b.label().to_string()));
        labels.extend([Card::Empty, Card::Unreadable, Card::Newer, Card::NeedsNewMaps].iter().map(|c| card_row(Slot::Autosave, c).1));
        labels.extend(super::super::start_menu::LEAVE_CHOICES.iter().map(|s| s.to_string()));
        for l in &labels {
            assert!(caps(l), "{l:?} is not in capitals");
        }
    }
    use super::super::files::Summary;
    use super::*;

    /// After a run that did not end by itself the launcher says so once and offers REPORT A PROBLEM before OPTION; the entry is gone once pressed.
    #[test]
    fn a_run_that_did_not_end_by_itself_offers_report_a_problem() {
        let mut l = Launcher::default();
        assert!(!shown(&l).contains(&Entry::ReportProblem), "a clean last run shows no such entry");
        l.closed_unexpectedly(std::env::temp_dir());
        assert_eq!(l.line.as_deref(), Some(CLOSED_LINE));
        assert_eq!(shown(&l), [Entry::New, Entry::ReportProblem, Entry::Option, Entry::Quit]);
        l.crash_dir = None;
        assert!(!shown(&l).contains(&Entry::ReportProblem));
    }

    /// Every picker row is one line (Fable's review): a long place ends in "..." at a word, within PLACE_MAX.
    #[test]
    fn long_places_are_cut_at_a_word() {
        assert_eq!(short_place("Pallet Town"), "PALLET TOWN");
        assert_eq!(short_place("Underground Path North Entrance"), "UNDERGROUND...");
        assert_eq!(short_place("Safari Zone Center Rest House"), "SAFARI ZONE...");
        assert_eq!(short_place("Diglett's Cave South Entrance"), "DIGLETT'S CAVE...");
        assert_eq!(short_place("Abcdefghijklmnopqrstuvwxyz"), "ABCDEFGHIJKLMN...");
        let world: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(firered_native_prototype::game_data("world.json")).unwrap()).unwrap();
        let maps = world["maps"].as_array().cloned().unwrap_or_else(|| world["maps"].as_object().unwrap().values().cloned().collect());
        for m in maps {
            let place = short_place(m["name"].as_str().unwrap());
            assert!(place.chars().count() <= PLACE_MAX, "{place}");
        }
    }

    fn game() -> Card {
        Card::Game(Summary { place: "Pallet Town".into(), saved_at: 0, play_seconds: 60, badges: 0, pokedex: 1, team: vec![1], trainer_id: 7, player: "RED".into() })
    }

    /// Design test 5: entries only when they apply.
    #[test]
    fn entries_appear_only_when_they_apply() {
        use Entry::*;
        assert_eq!(entries(None, false), [New, Option, Quit]);
        assert_eq!(entries(None, true), [Load, New, Option, Quit], "only an unreadable or newer save: the picker");
        assert_eq!(entries(Some(Slot::Autosave), true), [Continue, Load, New, Option, Quit]);
    }

    /// Design sections 3, 7.4 and 11 (V3-2, V3-5, V3-11): what each card offers and says; no card offers a bin.
    #[test]
    fn each_card_offers_what_applies() {
        use CardButton::*;
        let Card::Game(g) = game() else { unreachable!() };
        assert_eq!(card_buttons(&game()), [Load, Remove, Cancel]);
        assert_eq!(card_buttons(&Card::Damaged(g)), [Load, Remove, Cancel]);
        assert_eq!(card_buttons(&Card::Unreadable), [Remove, Cancel], "V3-5: only DELETE");
        assert_eq!(card_buttons(&Card::Newer), [Remove, Cancel], "V3-11: deleted, never loaded");
        assert_eq!(card_buttons(&Card::Empty), [Cancel]);
        assert_eq!(card_line(&Card::Unreadable), Some("This save can't be read."));
        assert_eq!(card_line(&Card::Newer), Some("Made by a newer version of the game."));
        assert_eq!(card_line(&game()), None);
    }

    /// Design test 1: the navigation table; up and down wrap.
    #[test]
    fn the_cursor_wraps_and_keys_map_to_presses() {
        assert_eq!(step(0, 5, Press::Up), 4);
        assert_eq!(step(4, 5, Press::Down), 0);
        assert_eq!(step(2, 3, Press::Choose), 2);
        assert_eq!(key(KeyCode::Enter), Some(Press::Choose));
        assert_eq!(key(KeyCode::Space), Some(Press::Choose));
        assert_eq!(key(KeyCode::Escape), Some(Press::Back));
        assert_eq!(key(KeyCode::KeyT), None);
    }

    /// H-4: CONTINUE says which save it is and when it was made.
    #[test]
    fn the_summary_names_the_save() {
        let s = summary(Slot::Manual(2), &game());
        assert!(s.starts_with("SAVE 2  ·  PALLET TOWN"), "a save without a time: no date ({s})");
        let mut timed = game();
        if let Card::Game(g) = &mut timed {
            g.saved_at = 1_795_953_600;
        }
        assert!(continue_line(Slot::Autosave, &timed).starts_with("AUTOSAVE, "));
        assert!(s.contains("PALLET TOWN") && s.contains("BADGES 0") && s.contains("POKéDEX 1"), "{s}");
        assert_eq!(summary(Slot::Autosave, &Card::Empty), "AUTOSAVE  NO SAVE");
        // V3-2, V3-11, V3-4: the questions in the design's words.
        assert_eq!(remove_question(Slot::Manual(2), &game()).question(), "Delete SAVE 2? It cannot be brought back.");
        assert_eq!(
            remove_question(Slot::Manual(2), &Card::Newer).question(),
            "SAVE 2 was made by a newer version of the game. Delete it? It cannot be brought back."
        );
        assert_eq!(
            Ask::NewGameOverAutosave("(RED, ROUTE 4, 1:12)".into()).question(),
            "Your AUTOSAVE holds another game (RED, ROUTE 4, 1:12) that no SAVE has. Start a new game? Its AUTOSAVE will be replaced."
        );
        // The delete key: any save but an empty card.
        assert!(deletable(&game()) && deletable(&Card::Unreadable) && deletable(&Card::Newer));
        assert!(!deletable(&Card::Empty));
        assert_eq!(key(KeyCode::Delete), Some(Press::PartyOrder));
    }
}

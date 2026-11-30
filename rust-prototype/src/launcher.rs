//! The launcher (BL-3014 step T2, design LAUNCHER-title-and-files.md version 2, D-128): the first screen.
//! The game's name, the world behind it, and a column of entries, each shown only when it applies:
//! CONTINUE (the newest of the four saves, whichever kind, and which one it is), LOAD GAME (the picker: the
//! AUTOSAVE card, then SAVE 1 to SAVE 3, each with LOAD, SAVE RECYCLE BIN and REMOVE), NEW GAME (at once; one
//! question when any save exists), OPTION and QUIT. In the game, OPTION's RETURN TO TITLE comes back here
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
    Option,
    Quit,
}

impl Entry {
    pub fn label(self) -> &'static str {
        match self {
            Entry::Continue => "CONTINUE",
            Entry::Load => "LOAD GAME",
            Entry::New => "NEW GAME",
            Entry::Option => "OPTION",
            Entry::Quit => "QUIT",
        }
    }
    fn icon(self) -> Icon {
        match self {
            Entry::Continue => Icon::Pokemon,
            Entry::Load => Icon::Save,
            Entry::New => Icon::Trainer,
            Entry::Option => Icon::Options,
            Entry::Quit => Icon::Exit,
        }
    }
    pub fn help(self) -> &'static str {
        match self {
            Entry::Continue => "Play on from your newest save.",
            Entry::Load => "Choose a save to play: the autosave or one of your three saves.",
            Entry::New => "Start a new game. Your saves are kept.",
            Entry::Option => "Settings for the whole game.",
            Entry::Quit => "Close the game.",
        }
    }
}

/// The entries that apply (H-2): CONTINUE only when a save holds a game; LOAD GAME when any save file or
/// copy is in the SAVE RECYCLE BIN (the picker also reaches the copies of an empty or unreadable save).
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
    Copies,
    Remove,
    Cancel,
}

impl CardButton {
    fn label(self) -> &'static str {
        match self {
            CardButton::Load => "LOAD",
            CardButton::Copies => "SAVE RECYCLE BIN",
            CardButton::Remove => "DELETE",
            CardButton::Cancel => "CANCEL",
        }
    }
}

/// The buttons a card offers: a game loads and can be removed; an unreadable save offers its copies and
/// REMOVE; a newer version's save and an empty one only their copies.
pub(super) fn card_buttons(card: &Card) -> Vec<CardButton> {
    use CardButton::*;
    match card {
        Card::Game(_) => vec![Load, Copies, Remove, Cancel],
        Card::Unreadable => vec![Copies, Remove, Cancel],
        Card::Newer | Card::Empty => vec![Copies, Cancel],
    }
}

/// A save the delete key (and DELETE) can move to the SAVE RECYCLE BIN: one with a game, or one that can't be
/// read; never an empty card or a newer version's save (H-18, section 3).
pub(super) fn deletable(card: &Card) -> bool {
    card_buttons(card).contains(&CardButton::Remove)
}

/// The one line a card's state says (section 3).
pub(super) fn card_line(card: &Card) -> Option<&'static str> {
    match card {
        Card::Empty => Some("No save here yet."),
        Card::Unreadable => Some("This save can't be read."),
        Card::Newer => Some("Made by a newer version of the game."),
        Card::Game(_) => None,
    }
}

/// What a YES / NO question on the launcher is about.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum Ask {
    NewGame,
    /// DELETE on a save (H-18): with its summary; the save goes to the SAVE RECYCLE BIN.
    Remove(Slot, String),
    PutBack(Slot, PathBuf),
    /// Delete on a copy in the SAVE RECYCLE BIN: for good.
    DeleteCopy(PathBuf),
    /// In the game: FireRed's save question before the title (H-13).
    Title,
    /// In the game: FireRed's save question before QUIT THE GAME (BL-3060).
    Quit,
}

impl Ask {
    fn question(&self) -> String {
        match self {
            Ask::NewGame => NEW_GAME_QUESTION.into(),
            Ask::Remove(slot, about) => format!("Delete {}? {about}. It goes to the SAVE RECYCLE BIN and can be put back.", slot.name()),
            Ask::DeleteCopy(_) => "Delete this copy for good? It cannot be brought back.".into(),
            Ask::PutBack(slot, _) => format!("Put this copy back as {}? What it holds now is kept as a copy.", slot.name()),
            Ask::Title | Ask::Quit => super::start_menu::SAVE_QUESTION.into(),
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

/// NEW GAME's one question when any save exists (section 3).
pub(super) const NEW_GAME_QUESTION: &str = "Start a new game? Your saves are kept.";

/// What a mouse is over on the launcher (H-14): an entry, a card, a card's button or a copy in the SAVE RECYCLE BIN.
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Hit {
    Entry(usize),
    Card(usize),
    Button(usize),
    Copy(usize),
}

/// Which page of the launcher is up.
#[derive(Clone, Debug, Default, PartialEq)]
enum Page {
    #[default]
    Entries,
    Cards,
    /// A card's panel buttons, with the highlighted one.
    Buttons(usize),
    /// A save's copies in the SAVE RECYCLE BIN, with the highlighted one.
    Copies(Vec<files::Copy>, usize),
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
    root: Option<Entity>,
    drawn: Option<String>,
}

impl Launcher {
    /// Opens with every save's card read again; CONTINUE highlighted when it applies (H-1).
    pub fn open_on(&mut self, base: PathBuf, world: &firered_native_prototype::World) {
        self.base = base;
        self.refresh(world);
        self.open = true;
        self.just_changed = true;
        self.cursor = 0;
        self.page = Page::Entries;
        self.question = None;
        self.line = None;
        self.pending = None;
    }
    /// Reads every card again (after REMOVE or PUT BACK).
    fn refresh(&mut self, world: &firered_native_prototype::World) {
        self.cards = Slot::ALL.iter().map(|s| files::card(&self.base, *s, world)).collect();
        self.newest = files::newest(&self.base, world);
        self.any_file = Slot::ALL.iter().any(|s| files::path(&self.base, *s).exists() || !files::earlier_copies(&self.base, *s).is_empty());
    }
    /// The launcher's drawn screen, for the smoke's fit check.
    pub fn root(&self) -> Option<Entity> {
        self.root
    }
    pub fn blocks_field(&self) -> bool {
        self.open || self.just_changed || self.question.as_ref().is_some_and(|(a, _)| matches!(a, Ask::Title | Ask::Quit))
    }
    /// A YES / NO question is up (the controller answers it as SAVE's).
    pub fn asking(&self) -> bool {
        self.question.is_some()
    }
    /// RETURN TO TITLE from OPTION, in the game: FireRed's save question first.
    pub fn ask_return(&mut self) {
        self.question = Some((Ask::Title, true));
        self.just_changed = true;
    }
    /// QUIT THE GAME from EXIT (BL-3060): FireRed's save question first, then the game closes.
    pub fn ask_quit(&mut self) {
        self.question = Some((Ask::Quit, true));
        self.just_changed = true;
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
) {
    let l = &mut *launcher;
    let moving = moved.read().count() > 0;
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
            (Hit::Copy(i), Page::Copies(_, c)) => {
                *c = i;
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
pub(super) fn controls(
    keys: Res<ButtonInput<KeyCode>>,
    buttons: Res<ButtonInput<MouseButton>>,
    mut launcher: ResMut<Launcher>,
    mut p: ResMut<Preferences>,
    s: Res<Simulation>,
) {
    let l = &mut *launcher;
    let clicked = std::mem::take(&mut l.click);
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
    if let Some((what, yes)) = l.question.clone() {
        let press = if clicked { Some(Press::Choose) } else if right { Some(Press::Back) } else { keys.get_just_pressed().find_map(|k| ask_key(*k)) };
        if let Some(pr) = press {
            let (yes, answer) = ask(yes, pr);
            l.question = Some((what.clone(), yes));
            let back = matches!(pr, Press::Back);
            match (what, answer) {
                // FireRed's save question: YES saves, NO does not, B stays in the game.
                // The B that closes it must not also reach the field (where Esc with nothing open quits).
                (Ask::Title | Ask::Quit, Some(_)) if back => {
                    l.question = None;
                    l.just_changed = true;
                }
                (Ask::Title, Some(save)) => {
                    l.question = None;
                    l.pending = Some(Act::Title { save });
                }
                (Ask::Quit, Some(save)) => {
                    l.question = None;
                    l.pending = Some(Act::Leave { save });
                }
                (Ask::NewGame, Some(true)) => {
                    l.question = None;
                    l.pending = Some(Act::New);
                }
                (Ask::Remove(slot, _), Some(true)) => {
                    l.question = None;
                    if let Err(e) = files::remove(&l.base, slot) {
                        l.line = Some(e);
                    }
                    l.refresh(&s.world);
                    l.page = Page::Cards;
                }
                (Ask::DeleteCopy(copy), Some(true)) => {
                    l.question = None;
                    if let Err(e) = files::delete_copy(&copy) {
                        l.line = Some(e);
                    }
                    l.refresh(&s.world);
                    let left = files::earlier_copies(&l.base, Slot::ALL[l.card_cursor]);
                    l.page = if left.is_empty() { Page::Cards } else { Page::Copies(left, 0) };
                }
                (Ask::PutBack(slot, copy), Some(true)) => {
                    l.question = None;
                    if let Err(e) = files::put_back(&l.base, slot, &copy) {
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
            // Delete (X): straight to DELETE's question; nothing on a card that cannot be deleted.
            Press::PartyOrder if deletable(&l.cards[l.card_cursor]) => {
                l.question = Some((Ask::Remove(slot, summary(slot, &l.cards[l.card_cursor])), false));
            }
            Press::PartyOrder => {}
            _ => l.card_cursor = step(l.card_cursor, Slot::ALL.len(), pr),
        },
        Page::Buttons(b) => {
            let buttons = card_buttons(&l.cards[l.card_cursor]);
            match pr {
                Press::Back => l.page = Page::Cards,
                Press::PartyOrder if deletable(&l.cards[l.card_cursor]) => {
                    l.question = Some((Ask::Remove(slot, summary(slot, &l.cards[l.card_cursor])), false));
                }
                Press::PartyOrder => {}
                Press::Choose => match buttons.get(b) {
                    Some(CardButton::Load) => l.pending = Some(Act::Load(slot)),
                    Some(CardButton::Copies) => {
                        let copies = files::earlier_copies(&l.base, slot);
                        if copies.is_empty() {
                            l.line = Some(format!("The SAVE RECYCLE BIN of {} is empty.", slot.name()));
                        } else {
                            l.page = Page::Copies(copies, 0);
                        }
                    }
                    Some(CardButton::Remove) => l.question = Some((Ask::Remove(slot, summary(slot, &l.cards[l.card_cursor])), false)),
                    Some(CardButton::Cancel) | None => l.page = Page::Cards,
                },
                _ => l.page = Page::Buttons(step(b, buttons.len(), pr)),
            }
        }
        Page::Copies(copies, c) => match pr {
            Press::Back => l.page = Page::Buttons(0),
            Press::PartyOrder => {
                if let Some(copy) = copies.get(c) {
                    l.question = Some((Ask::DeleteCopy(copy.path.clone()), false));
                }
            }
            Press::Choose => {
                if let Some(copy) = copies.get(c) {
                    l.question = Some((Ask::PutBack(slot, copy.path.clone()), false));
                }
            }
            _ => l.page = Page::Copies(copies.clone(), step(c, copies.len(), pr)),
        },
        Page::Entries => {
            let list = entries(l.newest, l.any_file);
            match pr {
                Press::Choose => match list.get(l.cursor.min(list.len() - 1)) {
                    Some(Entry::Continue) => l.pending = l.newest.map(Act::Load),
                    Some(Entry::Load) => {
                        l.page = Page::Cards;
                        l.card_cursor = l.newest.and_then(|n| Slot::ALL.iter().position(|s| *s == n)).unwrap_or(0);
                    }
                    // At once with no save; one question when any save exists (section 3).
                    Some(Entry::New) if l.newest.is_none() => l.pending = Some(Act::New),
                    Some(Entry::New) => l.question = Some((Ask::NewGame, false)),
                    Some(Entry::Option) => {
                        l.open = false;
                        l.just_changed = true;
                        l.from_option = true;
                        p.menu = true;
                        p.reset_pending = false;
                    }
                    Some(Entry::Quit) => l.pending = Some(Act::Quit),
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
        Card::Game(s) => short_place(&s.place),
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

/// A file size as players read it: KB under a megabyte, never "0.0 MB".
pub(super) fn size_text(bytes: u64) -> String {
    if bytes < 1_000_000 { format!("{} KB", bytes.div_ceil(1000).max(1)) } else { format!("{:.1} MB", bytes as f64 / 1e6) }
}

/// The SAVE RECYCLE BIN's help line: how many, their size, and what PUT BACK does.
pub(super) fn copies_line(count: usize, save: &str, bytes: u64) -> String {
    let (n, which) = if count == 1 { ("1 copy".to_string(), "it") } else { (format!("{count} copies"), "one") };
    format!("{n} of {save} in the SAVE RECYCLE BIN, {}. PUT BACK swaps {which} with the save.", size_text(bytes))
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

/// A row of the SAVE RECYCLE BIN: why it was kept and when.
fn copy_row(c: &files::Copy) -> String {
    format!("{}  ·  {}", c.why, super::persistence::when(c.at))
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
    let list = entries(l.newest, l.any_file);
    let cursor = l.cursor.min(list.len().saturating_sub(1));
    let pad_ui = pad.shows_pad();
    let state = format!("{} {cursor} {list:?} {:?} {} {:?} {:?} {pad_ui} {:?}", l.open, l.page, l.card_cursor, l.question, l.line, l.cards);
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
    // In the SAVE RECYCLE BIN the OK key's name is what it does, so the rows need not say it (Fable's review).
    if matches!(l.page, Page::Copies(..)) && l.question.is_none() {
        prompts[0].1 = "PUT BACK";
    }
    // The delete key, where it does something (H-18).
    let delete_here = l.question.is_none()
        && match &l.page {
            Page::Cards | Page::Buttons(_) => l.cards.get(l.card_cursor).is_some_and(deletable),
            Page::Copies(..) => true,
            Page::Entries => false,
        };
    if delete_here {
        prompts.insert(1, (if pad_ui { pad.name(Gb::West) } else { "Del" }, "DELETE"));
    }
    let slot = Slot::ALL[l.card_cursor];
    let help = match (&l.line, &l.page) {
        (Some(line), _) => line.clone(),
        (None, Page::Entries) => list.get(cursor).map_or_else(String::new, |e| e.help().to_string()),
        (None, Page::Copies(copies, _)) => {
            let bytes: u64 = copies.iter().filter_map(|c| std::fs::metadata(&c.path).ok()).map(|m| m.len()).sum();
            copies_line(copies.len(), &slot.name(), bytes)
        }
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
                    Page::Copies(copies, c) => {
                        parts::panel(m, Node { flex_direction: FlexDirection::Column, padding: UiRect::all(px(t::PANEL_PAD / 2.)), row_gap: px(6.), ..default() }, |list| {
                            list.spawn(kit.text(t::TAB, format!("SAVE RECYCLE BIN: {}", slot.name()), t::INK_SOFT));
                            for (i, copy) in copies.iter().enumerate().take(6) {
                                parts::list_row_with(list, &kit, Icon::Save, &copy_row(copy), "", i == *c, Accent::Flame, column_w - t::PANEL_PAD, (Button, Hit::Copy(i)));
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
                .with_children(|q| parts::dialog(q, &kit, &what.question(), *yes, None, Accent::Flame));
            }
        })
        .id();
    l.root = Some(root);
}

#[cfg(test)]
mod tests {
    /// D-185 (BL-3067): everything the player chooses or that names a state is in capitals, as FireRed has
    /// them (its é in POKéMON is FireRed's own); sentences stay in sentence case.
    #[test]
    fn choices_and_states_are_in_capitals() {
        let caps = |s: &str| !s.chars().any(|c| c.is_ascii_lowercase());
        let mut labels: Vec<String> = [Entry::Continue, Entry::Load, Entry::New, Entry::Option, Entry::Quit].iter().map(|e| e.label().to_string()).collect();
        labels.extend([CardButton::Load, CardButton::Copies, CardButton::Remove, CardButton::Cancel].iter().map(|b| b.label().to_string()));
        labels.extend([Card::Empty, Card::Unreadable, Card::Newer].iter().map(|c| card_row(Slot::Autosave, c).1));
        labels.extend(super::super::start_menu::LEAVE_CHOICES.iter().map(|s| s.to_string()));
        for l in &labels {
            assert!(caps(l), "{l:?} is not in capitals");
        }
    }
    use super::super::files::Summary;
    use super::*;

    /// Every picker row is one line (Fable's review): a long place ends in "..." at a word, within PLACE_MAX.
    #[test]
    fn long_places_are_cut_at_a_word_and_copies_read_plainly() {
        assert_eq!(short_place("Pallet Town"), "PALLET TOWN");
        assert_eq!(short_place("Underground Path North Entrance"), "UNDERGROUND...");
        assert_eq!(short_place("Safari Zone Center Rest House"), "SAFARI ZONE...");
        assert_eq!(short_place("Diglett's Cave South Entrance"), "DIGLETT'S CAVE...");
        assert_eq!(short_place("Abcdefghijklmnopqrstuvwxyz"), "ABCDEFGHIJKLMN...");
        let world: serde_json::Value = serde_json::from_str(include_str!("../data/world.json")).unwrap();
        let maps = world["maps"].as_array().cloned().unwrap_or_else(|| world["maps"].as_object().unwrap().values().cloned().collect());
        for m in maps {
            let place = short_place(m["name"].as_str().unwrap());
            assert!(place.chars().count() <= PLACE_MAX, "{place}");
        }
        assert_eq!(copies_line(1, "SAVE 2", 2_345), "1 copy of SAVE 2 in the SAVE RECYCLE BIN, 3 KB. PUT BACK swaps it with the save.");
        assert_eq!(copies_line(2, "SAVE 2", 1_500_000), "2 copies of SAVE 2 in the SAVE RECYCLE BIN, 1.5 MB. PUT BACK swaps one with the save.");
        assert_eq!(size_text(0), "1 KB");
    }

    fn game() -> Card {
        Card::Game(Summary { place: "Pallet Town".into(), saved_at: 0, play_seconds: 60, badges: 0, pokedex: 1, team: vec![1] })
    }

    /// Design test 5: entries only when they apply.
    #[test]
    fn entries_appear_only_when_they_apply() {
        use Entry::*;
        assert_eq!(entries(None, false), [New, Option, Quit]);
        assert_eq!(entries(None, true), [Load, New, Option, Quit], "only copies or an unreadable save: the picker");
        assert_eq!(entries(Some(Slot::Autosave), true), [Continue, Load, New, Option, Quit]);
    }

    /// Design sections 3 and 7.4: what each card offers and says.
    #[test]
    fn each_card_offers_what_applies() {
        use CardButton::*;
        assert_eq!(card_buttons(&game()), [Load, Copies, Remove, Cancel]);
        assert_eq!(card_buttons(&Card::Unreadable), [Copies, Remove, Cancel]);
        assert_eq!(card_buttons(&Card::Newer), [Copies, Cancel], "a newer version's save is never loaded or removed here");
        assert_eq!(card_buttons(&Card::Empty), [Copies, Cancel]);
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
        assert_eq!(
            Ask::Remove(Slot::Manual(3), "SAVE 3  ·  PALLET TOWN".into()).question(),
            "Delete SAVE 3? SAVE 3  ·  PALLET TOWN. It goes to the SAVE RECYCLE BIN and can be put back."
        );
        assert_eq!(Ask::DeleteCopy(PathBuf::new()).question(), "Delete this copy for good? It cannot be brought back.");
        // The delete key: a game or an unreadable save, never an empty card or a newer version's save.
        assert!(deletable(&game()) && deletable(&Card::Unreadable));
        assert!(!deletable(&Card::Empty) && !deletable(&Card::Newer));
        assert_eq!(key(KeyCode::Delete), Some(Press::PartyOrder));
    }
}

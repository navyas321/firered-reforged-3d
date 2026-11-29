//! The launcher (BL-3014 step T2, design LAUNCHER-title-and-files.md version 2, D-128): the first screen.
//! The game's name, the world behind it, and a column of entries, each shown only when it applies:
//! CONTINUE (the newest of the four saves, whichever kind, and which one it is), LOAD GAME (the picker: the
//! AUTOSAVE card, then SAVE 1 to SAVE 3), NEW GAME (at once; one question when any save exists), OPTION and
//! QUIT. Test runs never see it (H-15). The work that changes the game in play is done by the field's input,
//! which owns the world: this screen only asks for it (`pending`).
use super::files::{self, Card, Slot};
use super::start_menu::{Press, ask, ask_key};
use super::ui_icons::{Icon, Icons};
use super::ui_parts::{self as parts, Kit};
use super::ui_tokens::{self as t, Accent, Fonts};
use super::Preferences;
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

/// The entries that apply (H-2): CONTINUE and LOAD GAME only when a save holds a game.
pub(super) fn entries(newest: Option<Slot>) -> Vec<Entry> {
    let mut out = Vec::new();
    if newest.is_some() {
        out.extend([Entry::Continue, Entry::Load]);
    }
    out.extend([Entry::New, Entry::Option, Entry::Quit]);
    out
}

/// What the screen asks the field's input to do.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Act {
    /// CONTINUE or LOAD GAME: play this save.
    Load(Slot),
    New,
    Quit,
}

/// What choosing a card in the picker does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Outcome {
    Do(Act),
    Line(&'static str),
}

/// LOAD GAME plays a save that holds a game; an empty, unreadable or newer one says why not (section 3).
pub(super) fn choose_card(card: &Card, slot: Slot) -> Outcome {
    match card {
        Card::Game(_) => Outcome::Do(Act::Load(slot)),
        Card::Empty => Outcome::Line("No save here yet."),
        Card::Unreadable => Outcome::Line("This save can't be read."),
        Card::Newer => Outcome::Line("Made by a newer version of the game."),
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
/// as Enter: "press start"), Esc, Backspace or Shift go back.
fn key(k: KeyCode) -> Option<Press> {
    match k {
        KeyCode::ArrowUp | KeyCode::KeyW => Some(Press::Up),
        KeyCode::ArrowDown | KeyCode::KeyS => Some(Press::Down),
        KeyCode::Space | KeyCode::Enter => Some(Press::Choose),
        KeyCode::Escape | KeyCode::Backspace | KeyCode::ShiftLeft => Some(Press::Back),
        _ => None,
    }
}

/// NEW GAME's one question when any save exists (section 3).
pub(super) const NEW_GAME_QUESTION: &str = "Start a new game? Your saves are kept.";

#[derive(Resource, Default)]
pub(super) struct Launcher {
    pub open: bool,
    /// The folder the saves are in.
    pub base: PathBuf,
    /// The four cards, in the picker's order (`Slot::ALL`).
    pub cards: Vec<Card>,
    /// CONTINUE's save.
    pub newest: Option<Slot>,
    cursor: usize,
    /// The picker (LOAD GAME) is open.
    picking: bool,
    card_cursor: usize,
    /// NEW GAME's question, with YES (true) or NO highlighted.
    pub asking: Option<bool>,
    line: Option<&'static str>,
    /// Asked of the field's input, which does it and closes the launcher.
    pub pending: Option<Act>,
    /// OPTION was opened from here: the launcher comes back when it closes.
    from_option: bool,
    /// Opened or closed this frame: the key that did it must not also act on the field.
    pub just_changed: bool,
    root: Option<Entity>,
    drawn: Option<String>,
}

impl Launcher {
    /// Opens with every save's card read again; CONTINUE highlighted when it applies (H-1).
    pub fn open_on(&mut self, base: PathBuf, world: &firered_native_prototype::World) {
        self.cards = Slot::ALL.iter().map(|s| files::card(&base, *s, world)).collect();
        self.newest = files::newest(&base, world);
        self.base = base;
        self.open = true;
        self.just_changed = true;
        self.cursor = 0;
        self.picking = false;
        self.asking = None;
        self.line = None;
        self.pending = None;
    }
    pub fn blocks_field(&self) -> bool {
        self.open || self.just_changed
    }
    fn card(&self, slot: Slot) -> Option<&Card> {
        Slot::ALL.iter().position(|s| *s == slot).and_then(|i| self.cards.get(i))
    }
}

/// Moves the cursor, opens the picker, asks, and hands the choice to the field's input.
pub(super) fn controls(keys: Res<ButtonInput<KeyCode>>, mut launcher: ResMut<Launcher>, mut p: ResMut<Preferences>) {
    let l = &mut *launcher;
    l.just_changed = false;
    if l.from_option && !p.menu {
        l.from_option = false;
        l.open = true;
        l.just_changed = true;
        return;
    }
    if !l.open || l.pending.is_some() {
        return;
    }
    if let Some(yes) = l.asking {
        if let Some(pr) = keys.get_just_pressed().find_map(|k| ask_key(*k)) {
            let (yes, answer) = ask(yes, pr);
            l.asking = Some(yes);
            match answer {
                Some(true) => {
                    l.asking = None;
                    l.pending = Some(Act::New);
                }
                Some(false) => l.asking = None,
                None => {}
            }
        }
        return;
    }
    let Some(pr) = keys.get_just_pressed().find_map(|k| key(*k)) else { return };
    l.line = None;
    if l.picking {
        match pr {
            Press::Back => l.picking = false,
            Press::Choose => {
                let slot = Slot::ALL[l.card_cursor];
                match choose_card(&l.cards[l.card_cursor], slot) {
                    Outcome::Do(act) => l.pending = Some(act),
                    Outcome::Line(line) => l.line = Some(line),
                }
            }
            _ => l.card_cursor = step(l.card_cursor, Slot::ALL.len(), pr),
        }
        return;
    }
    let list = entries(l.newest);
    match pr {
        Press::Choose => match list.get(l.cursor.min(list.len() - 1)) {
            Some(Entry::Continue) => l.pending = l.newest.map(Act::Load),
            Some(Entry::Load) => {
                l.picking = true;
                l.card_cursor = l.newest.and_then(|n| Slot::ALL.iter().position(|s| *s == n)).unwrap_or(0);
            }
            // At once with no save; one question when any save exists (section 3).
            Some(Entry::New) if l.newest.is_none() => l.pending = Some(Act::New),
            Some(Entry::New) => l.asking = Some(false),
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
        Press::Back => {}
        _ => l.cursor = step(l.cursor, list.len(), pr),
    }
}

/// One card's line in the picker: the save's name and place, and its play time.
fn card_row(slot: Slot, card: &Card) -> (String, String) {
    let what = match card {
        Card::Empty => "No save".to_string(),
        Card::Unreadable => "Can't be read".into(),
        Card::Newer => "Newer version".into(),
        Card::Game(s) => s.place.to_uppercase(),
    };
    let time = match card {
        Card::Game(s) => super::start_menu::play_clock(s.play_seconds),
        _ => String::new(),
    };
    (format!("{}  {what}", slot.name()), time)
}

/// Which save and when it was made ("SAVE 2, today at 03:40"); a save from before save times has none.
fn which(slot: Slot, saved_at: u64) -> String {
    if saved_at == 0 { slot.name() } else { format!("{}, {}", slot.name(), super::persistence::when(saved_at)) }
}

/// CONTINUE's line (H-4): which save, when, the place and time played.
pub(super) fn continue_line(slot: Slot, card: &Card) -> String {
    match card {
        Card::Game(s) => format!("{}  ·  {}  ·  {}", which(slot, s.saved_at), s.place.to_uppercase(), super::start_menu::play_clock(s.play_seconds)),
        _ => card_row(slot, card).0,
    }
}

/// A card's full summary on the picker's help line: also badges and Pokédex.
pub(super) fn summary(slot: Slot, card: &Card) -> String {
    match card {
        Card::Game(s) => format!("{}  ·  BADGES {}  ·  POKéDEX {}", continue_line(slot, card), s.badges, s.pokedex),
        _ => card_row(slot, card).0,
    }
}

/// Draws the launcher while it is open.
pub(super) fn draw(mut c: Commands, mut launcher: ResMut<Launcher>, fonts: Option<Res<Fonts>>, icons: Option<Res<Icons>>, pad: Res<super::gamepad::Pad>) {
    let l = &mut *launcher;
    if !l.open {
        if let Some(root) = l.root.take() {
            c.entity(root).despawn();
        }
        l.drawn = None;
        return;
    }
    let (Some(fonts), Some(icons)) = (fonts, icons) else { return };
    let list = entries(l.newest);
    let cursor = l.cursor.min(list.len().saturating_sub(1));
    let pad_ui = pad.shows_pad();
    let state = format!("{cursor} {list:?} {} {} {:?} {:?} {pad_ui} {:?}", l.picking, l.card_cursor, l.asking, l.line, l.cards);
    if l.drawn.as_ref() == Some(&state) {
        return;
    }
    if let Some(root) = l.root.take() {
        c.entity(root).despawn();
    }
    l.drawn = Some(state);
    let kit = Kit { fonts: &fonts, icons: &icons, mock: false };
    use bevy::input::gamepad::GamepadButton as Gb;
    let back = l.picking || l.asking.is_some();
    let prompts: Vec<(&str, &str)> = match (pad_ui, back) {
        (true, true) => vec![(pad.name(Gb::South), "OK"), (pad.name(Gb::East), "BACK")],
        (true, false) => vec![(pad.name(Gb::South), "OK")],
        (false, true) => vec![("Space / Enter", "OK"), ("Esc", "BACK")],
        (false, false) => vec![("Space / Enter", "OK")],
    };
    let help = match (l.line, l.picking) {
        (Some(line), _) => line.to_string(),
        (None, true) => summary(Slot::ALL[l.card_cursor], &l.cards[l.card_cursor]),
        (None, false) => list.get(cursor).map_or_else(String::new, |e| e.help().to_string()),
    };
    let continue_text = l.newest.and_then(|n| l.card(n).map(|c| continue_line(n, c)));
    let root = c
        .spawn((
            Node { position_type: PositionType::Absolute, width: percent(100.), height: percent(100.), ..default() },
            GlobalZIndex(t::MENU_Z),
        ))
        .with_children(|root| {
            // A soft veil on the menu's side, so the entries never sit on the bare scene (section 3a).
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
                width: px(t::MENU_W),
                flex_direction: FlexDirection::Column,
                row_gap: px(t::GAP_BUTTONS),
                ..default()
            })
            .with_children(|m| {
                if l.picking {
                    // The AUTOSAVE card, then the manual saves, under their headings (H-5).
                    for (i, slot) in Slot::ALL.iter().enumerate() {
                        if i == 0 {
                            m.spawn(kit.text(t::TAB, "AUTOSAVE", t::PAPER));
                        } else if i == 1 {
                            m.spawn(kit.text(t::TAB, "MANUAL SAVES", t::PAPER));
                        }
                        let (name, time) = card_row(*slot, &l.cards[i]);
                        parts::list_row(m, &kit, Icon::Save, &name, &time, i == l.card_cursor, Accent::Flame, t::MENU_W);
                    }
                } else {
                    for (i, e) in list.iter().enumerate() {
                        parts::menu_button(m, &kit, e.label(), e.icon(), Accent::Flame, i == cursor, Accent::Flame);
                        if *e == Entry::Continue {
                            if let Some(line) = &continue_text {
                                m.spawn(kit.text(t::BODY_SMALL, line.clone(), t::PAPER));
                            }
                        }
                    }
                }
            });
            parts::help_line(root, &kit, &help);
            parts::prompt_bar(root, &kit, &prompts);
            if let Some(yes) = l.asking {
                root.spawn(Node {
                    position_type: PositionType::Absolute,
                    width: percent(100.),
                    height: percent(100.),
                    justify_content: JustifyContent::Center,
                    align_items: AlignItems::Center,
                    ..default()
                })
                .with_children(|q| parts::dialog(q, &kit, NEW_GAME_QUESTION, yes, None, Accent::Flame));
            }
        })
        .id();
    l.root = Some(root);
}

#[cfg(test)]
mod tests {
    use super::super::files::Summary;
    use super::*;

    fn game() -> Card {
        Card::Game(Summary { place: "Pallet Town".into(), saved_at: 0, play_seconds: 60, badges: 0, pokedex: 1, team: vec![1] })
    }

    /// Design test 5: entries only when they apply.
    #[test]
    fn entries_appear_only_when_they_apply() {
        use Entry::*;
        assert_eq!(entries(None), [New, Option, Quit]);
        assert_eq!(entries(Some(Slot::Autosave)), [Continue, Load, New, Option, Quit]);
    }

    /// Design tests 2 and 4: what choosing a card does.
    #[test]
    fn choosing_a_card_loads_it_or_says_why_not() {
        assert_eq!(choose_card(&game(), Slot::Manual(2)), Outcome::Do(Act::Load(Slot::Manual(2))));
        assert_eq!(choose_card(&game(), Slot::Autosave), Outcome::Do(Act::Load(Slot::Autosave)));
        assert_eq!(choose_card(&Card::Empty, Slot::Manual(1)), Outcome::Line("No save here yet."));
        assert_eq!(choose_card(&Card::Unreadable, Slot::Manual(1)), Outcome::Line("This save can't be read."));
        assert_eq!(choose_card(&Card::Newer, Slot::Manual(3)), Outcome::Line("Made by a newer version of the game."));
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
        assert_eq!(summary(Slot::Autosave, &Card::Empty), "AUTOSAVE  No save");
    }
}

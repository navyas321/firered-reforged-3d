//! The FAME CHECKER's two screens (0.17.0; fame_checker.c): the list of the people FireRed has shown the player, and a person's six
//! facts. The key item in the BAG (FieldUseFunc_FameChecker) and the registered SELECT open it; B on the list (or CANCEL, the list's last
//! row) closes it, and from the BAG it gives back to the BAG (item_use.c UseFameCheckerFromBag returns to the bag menu). What the people,
//! the facts and the words are is fame_checker.rs (the library); this file is only the screens: the keys and the drawing, in the
//! game's UI style (ui_parts, ui_tokens), like the other screens.
//!
//! Not built, said in the pull request: FireRed's PICK MODE (START turns a person's picture and the spinning ball on) and its mouse
//! pointer; the list shows what pick mode shows (the person's line, or the letter once every fact is found) beside the picture.
use super::bag_screen::BagScreen;
use super::persistence;
use super::ui_icons::{Icon, Icons};
use super::ui_parts::{self as parts, Kit, Portrait};
use super::ui_tokens::{self as t, Accent, Fonts};
use bevy::input::gamepad::GamepadButton as Gb;
use bevy::prelude::*;
use firered_native_prototype::fame_checker::{self as fame, FACTS, FameChecker, Row, Slot};

/// The rows of the list shown at once.
const VISIBLE: usize = 7;
/// The facts' places in a row.
const COLUMNS: usize = 3;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum Page {
    #[default]
    List,
    Facts,
}

/// One press on the open screen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Press {
    Up,
    Down,
    Left,
    Right,
    Confirm,
    Back,
}

#[derive(Resource, Default)]
pub(super) struct FameScreen {
    pub open: bool,
    /// Closed this frame: the key that closed it must not also act on the field.
    pub just_closed: bool,
    /// Opened from the BAG: closing gives the BAG back.
    pub from_bag: bool,
    pub page: Page,
    /// The list's cursor (the last row is CANCEL) and the first row shown.
    pub cursor: usize,
    top: usize,
    /// The person whose facts are shown, the fact the cursor is on, and the page of its words.
    pub person: usize,
    pub slot: usize,
    pub read: usize,
    /// The model of the person the screen shows (a person with a picture of the game's own), for dex_model.
    pub model_key: Option<String>,
    root: Option<Entity>,
    drawn: Option<String>,
}

impl FameScreen {
    pub fn blocks_field(&self) -> bool {
        self.open || self.just_closed
    }

    /// Opens at the top of the list.
    pub fn begin(&mut self, from_bag: bool) {
        *self = FameScreen { open: true, from_bag, ..default() };
    }

    /// One key. `rows` is the list (CANCEL not in it) and `slots` the six facts of `self.person`. True when the screen closed.
    pub fn press(&mut self, press: Press, rows: &[Row], slots: &[Slot]) -> bool {
        match self.page {
            Page::List => {
                let last = rows.len();
                match press {
                    Press::Up => self.cursor = self.cursor.saturating_sub(1),
                    Press::Down => self.cursor = (self.cursor + 1).min(last),
                    Press::Back => return self.close(),
                    Press::Confirm if self.cursor >= last => return self.close(),
                    // fame_checker.c Task_TopMenuHandleInput: A opens the facts of a person who has any (personHasUnlockedPanels).
                    Press::Confirm => {
                        if let Some(row) = rows.get(self.cursor).filter(|r| r.found > 0) {
                            self.person = row.person;
                            self.page = Page::Facts;
                            self.slot = 0;
                            self.read = 0;
                        }
                    }
                    _ => {}
                }
                self.top = self.top.min(self.cursor).max((self.cursor + 1).saturating_sub(VISIBLE));
            }
            Page::Facts => match press {
                Press::Back => {
                    self.page = Page::List;
                    self.read = 0;
                }
                Press::Confirm => {
                    let pages = slots.get(self.slot).map_or(0, |s| s.words.pages.len());
                    if pages > 1 {
                        self.read = (self.read + 1) % pages;
                    }
                }
                _ => {
                    let at = self.slot;
                    self.slot = match press {
                        Press::Left if at % COLUMNS > 0 => at - 1,
                        Press::Right if at % COLUMNS + 1 < COLUMNS && at + 1 < FACTS => at + 1,
                        Press::Up if at >= COLUMNS => at - COLUMNS,
                        Press::Down if at + COLUMNS < FACTS => at + COLUMNS,
                        _ => at,
                    };
                    if self.slot != at {
                        self.read = 0;
                    }
                }
            },
        }
        false
    }

    fn close(&mut self) -> bool {
        self.open = false;
        self.just_closed = true;
        true
    }
}

/// The people the screen lists and the six places of the person it shows, from the save.
pub(super) fn view(session: &persistence::Session, screen: &FameScreen) -> (Vec<Row>, Vec<Slot>) {
    let (data, state) = (&session.data.fame, &session.state);
    let checker = state.fame_checker.clone().unwrap_or_else(FameChecker::new);
    let rows = fame::rows(data, &checker, state.events.flag_get(data.giovanni_fought));
    let slots = if screen.page == Page::Facts { fame::slots(data, &checker, screen.person, state.player_name(), state.rival_name()) } else { Vec::new() };
    (rows, slots)
}

/// The person on screen: the one whose facts are shown, or the list's highlighted one (None on CANCEL).
fn shown_person(screen: &FameScreen, rows: &[Row]) -> Option<usize> {
    match screen.page {
        Page::Facts => Some(screen.person),
        Page::List => rows.get(screen.cursor).map(|r| r.person),
    }
}

/// The model key of a person who has been met (a silhouette has none), when the game has a model of its own for them: the object's
/// picture first (the four people FireRed draws from a sheet of their own), else the trainer picture, through the people table.
pub(super) fn model_of(catalog: &super::models::Catalog, session: &persistence::Session, person: usize) -> Option<String> {
    let p = session.data.fame.persons.get(person)?;
    if session.state.fame_checker.as_ref()?.persons.get(person)?.pick != fame::COLORED {
        return None;
    }
    let specs: Vec<&str> = p.graphic.iter().map(String::as_str).chain([p.pic.as_str()]).collect();
    super::models::foe_trainer_key(catalog, &specs).map(str::to_string)
}

/// Reads the keys while the screen is open.
pub(super) fn controls(
    mut screen: ResMut<FameScreen>,
    keys: Res<ButtonInput<KeyCode>>,
    session: Res<persistence::Session>,
    mut bag: ResMut<BagScreen>,
    mut hand: ResMut<super::hand_back::HandBack>,
    catalog: Option<Res<super::models::Catalog>>,
) {
    screen.just_closed = false;
    if !screen.open {
        return;
    }
    let (rows, slots) = view(&session, &screen);
    screen.model_key = shown_person(&screen, &rows).zip(catalog.as_ref()).and_then(|(p, c)| model_of(c, &session, p));
    // The screen that gave it the keys this frame spent them (hand_back.rs).
    if hand.keys_used() {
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
        (KeyCode::Escape, Press::Back),
    ];
    for (key, press) in presses {
        if !keys.just_pressed(key) {
            continue;
        }
        hand.by_key();
        if screen.press(press, &rows, &slots) {
            screen.model_key = None;
            if screen.from_bag {
                bag.hidden = false;
            }
        }
        break;
    }
}

/// `--fame-demo list|facts` (with `--capture <folder>`): opens the screen on a save with a few people met and facts found, for the pictures
/// (the release's pictures script). Nothing else reads it.
pub(super) fn demo(mut done: Local<bool>, mut screen: ResMut<FameScreen>, mut session: ResMut<persistence::Session>) {
    if std::mem::replace(&mut *done, true) {
        return;
    }
    let args: Vec<String> = std::env::args().collect();
    let Some(mode) = args.iter().position(|a| a == "--fame-demo").and_then(|i| args.get(i + 1)) else { return };
    let checker = session.state.fame_checker.get_or_insert_with(FameChecker::new);
    for (who, fact) in [(0, 0), (0, 1), (0, 2), (2, 0), (2, 1), (3, 0), (4, 0), (14, 0), (14, 1)] {
        checker.set_flavor(who, fact);
    }
    for who in [2, 3] {
        checker.update_pick(who, u16::from(fame::COLORED));
    }
    screen.begin(false);
    if mode == "facts" {
        screen.page = Page::Facts;
        screen.person = 0;
        screen.slot = 1;
    }
}

/// The list's words for a row: how many facts of the six are found.
fn count(found: usize) -> String {
    format!("{found}/{FACTS}")
}

/// What the screen draws, for the redraw's comparison and the tests.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct Shown {
    pub page: Page,
    /// The list: each person's name and facts found, then CANCEL; the cursor's row.
    pub names: Vec<(String, usize)>,
    pub cursor: usize,
    /// The facts page: which are found.
    pub found: Vec<bool>,
    pub slot: usize,
    /// The words beside or under: the person's heading or letter (the list) or the fact's lines (the facts).
    pub words: Vec<String>,
}

/// The screen's lines from the save: one rule for the list and the facts.
pub(super) fn shown(session: &persistence::Session, screen: &FameScreen) -> Shown {
    let (rows, slots) = view(session, screen);
    let (data, state) = (&session.data.fame, &session.state);
    let checker = state.fame_checker.clone().unwrap_or_else(FameChecker::new);
    let mut s = Shown { page: screen.page, cursor: screen.cursor, slot: screen.slot, ..default() };
    s.names = rows.iter().map(|r| (r.name.clone(), r.found)).collect();
    s.names.push((data.cancel.clone(), 0));
    match screen.page {
        Page::List => {
            if let Some(row) = rows.get(screen.cursor) {
                if let Some(w) = fame::pick_words(data, &checker, row.person, state.player_name(), state.rival_name()) {
                    s.words.push(w.heading);
                    s.words.extend(w.pages);
                }
            }
        }
        Page::Facts => {
            s.found = slots.iter().map(|x| x.found).collect();
            if let Some(slot) = slots.get(screen.slot).filter(|x| x.found) {
                s.words = vec![slot.place.clone(), slot.who.clone(), slot.words.heading.clone(), slot.words.pages.get(screen.read).cloned().unwrap_or_default()];
            }
        }
    }
    s
}

/// Draws the screen while it is open.
#[allow(clippy::too_many_arguments)]
pub(super) fn draw(
    mut c: Commands,
    mut screen: ResMut<FameScreen>,
    session: Res<persistence::Session>,
    fonts: Option<Res<Fonts>>,
    icons: Option<Res<Icons>>,
    pad: Res<super::gamepad::Pad>,
    live: Res<super::dex_model::DexModel>,
) {
    let screen = &mut *screen;
    if !screen.open {
        if let Some(root) = screen.root.take() {
            c.entity(root).despawn();
        }
        screen.drawn = None;
        return;
    }
    let (Some(fonts), Some(icons)) = (fonts, icons) else { return };
    let (rows, _) = view(&session, screen);
    let shown = shown(&session, screen);
    let who = shown_person(screen, &rows).and_then(|p| session.data.fame.persons.get(p));
    let picture = screen.model_key.as_deref().and_then(|k| live.picture(k));
    let pad_ui = pad.shows_pad();
    let state = format!("{shown:?} {} {} {pad_ui}", picture.is_some(), screen.read);
    if screen.drawn.as_ref() == Some(&state) {
        return;
    }
    if let Some(root) = screen.root.take() {
        c.entity(root).despawn();
    }
    screen.drawn = Some(state);
    let kit = Kit { fonts: &fonts, icons: &icons, mock: false };
    let accent = Accent::Gold;
    let confirm = if pad_ui { pad.name(Gb::South) } else { super::prompt_keys::OK };
    let back = if pad_ui { pad.name(Gb::East) } else { super::prompt_keys::BACK };
    // A person without a picture of the game's own is drawn by the first letter of the name (the disc's own letter).
    let disc = |name: &str| picture.clone().unwrap_or_else(|| Portrait::Letter(name.chars().next().unwrap_or('?')));
    let name = who.map(|p| p.name.clone()).unwrap_or_default();
    let root = c
        .spawn((
            Node { position_type: PositionType::Absolute, width: percent(100.), height: percent(100.), flex_direction: FlexDirection::Column, ..default() },
            GlobalZIndex(t::MENU_Z),
        ))
        .with_children(|root| {
            parts::screen_backdrop(root);
            parts::header(root, &kit, accent, Icon::KeyItem, "FAME CHECKER", |_| {});
            root.spawn(Node {
                flex_grow: 1.,
                padding: UiRect::new(px(t::MARGIN), px(t::MARGIN), px(t::SCREEN_TOP_GAP), px(t::SCREEN_BOTTOM_GAP)),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Start,
                column_gap: px(t::SCREEN_COLUMN_GAP),
                ..default()
            })
            .with_children(|body| match shown.page {
                Page::List => {
                    body.spawn(Node { flex_direction: FlexDirection::Column, row_gap: px(t::PANEL_ROW_GAP / 2.), ..default() }).with_children(|list| {
                        let top = screen.top.min(shown.names.len().saturating_sub(1));
                        for (i, (row_name, found)) in shown.names.iter().enumerate().skip(top).take(VISIBLE) {
                            let cancel = i + 1 == shown.names.len();
                            let (icon, number) = if cancel { (Icon::Exit, String::new()) } else { (Icon::Trainer, count(*found)) };
                            parts::list_row(list, &kit, icon, row_name, &number, i == shown.cursor, accent, t::CARD_W);
                        }
                    });
                    if who.is_some() {
                        body.spawn(Node { flex_direction: FlexDirection::Column, align_items: AlignItems::Center, row_gap: px(t::PANEL_ROW_GAP), ..default() }).with_children(|side| {
                            parts::big_disc(side, &kit, Some(disc(&name)));
                            if !shown.words.is_empty() {
                                parts::panel(side, Node { width: px(t::CARD_W), padding: UiRect::all(px(t::PANEL_PAD)), flex_direction: FlexDirection::Column, row_gap: px(t::PANEL_ROW_GAP), ..default() }, |p| {
                                    for (n, line) in shown.words.iter().enumerate() {
                                        p.spawn(kit.text(if n == 0 { t::ROW_NAME } else { t::BODY }, line.clone(), t::INK));
                                    }
                                });
                            }
                        });
                    }
                }
                Page::Facts => {
                    body.spawn(Node { flex_direction: FlexDirection::Column, align_items: AlignItems::Center, row_gap: px(t::PANEL_ROW_GAP), ..default() }).with_children(|col| {
                        col.spawn(kit.text(t::DETAIL_NAME, name.clone(), t::INK));
                        // The six places, three to a row: a number where a fact is found, a question mark where it is not.
                        for r in 0..FACTS.div_ceil(COLUMNS) {
                            col.spawn(Node { column_gap: px(t::PANEL_ROW_GAP), ..default() }).with_children(|row| {
                                for i in r * COLUMNS..((r + 1) * COLUMNS).min(FACTS) {
                                    let mark = if shown.found.get(i).copied().unwrap_or(false) { char::from_digit(i as u32 + 1, 10).unwrap_or('?') } else { '?' };
                                    parts::box_slot(row, &kit, Some(Portrait::Letter(mark)), i == shown.slot, false, accent);
                                }
                            });
                        }
                        parts::panel(col, Node { width: px(t::CARD_PANEL_W), padding: UiRect::all(px(t::PANEL_PAD)), flex_direction: FlexDirection::Column, row_gap: px(t::PANEL_ROW_GAP), ..default() }, |p| {
                            if shown.words.is_empty() {
                                p.spawn(kit.text(t::BODY, "Nothing has been found here yet.", t::INK_SOFT));
                            }
                            for (n, line) in shown.words.iter().enumerate() {
                                if !line.is_empty() {
                                    p.spawn(kit.text(if n < 2 { t::ROW_NAME } else { t::BODY }, line.clone(), if n < 2 { t::INK_SOFT } else { t::INK }));
                                }
                            }
                        });
                    });
                }
            });
            let help = match shown.page {
                Page::List if shown.cursor + 1 == shown.names.len() => session.data.fame.closed.clone(),
                Page::List => shown.names.get(shown.cursor).map_or(String::new(), |(_, found)| if *found == 0 { "No facts found yet.".into() } else { format!("{found} of {FACTS} facts found.") }),
                Page::Facts => String::new(),
            };
            parts::help_line(root, &kit, &help);
            parts::prompt_bar(root, &kit, &[(confirm, if shown.page == Page::List { "FACTS" } else { "NEXT PAGE" }), (back, "BACK")]);
        })
        .id();
    screen.root = Some(root);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(person: usize, found: usize) -> Row {
        Row { person, name: format!("P{person}"), met: true, found }
    }

    /// The list stops at its ends, CANCEL (the row after the last person) closes, A opens a person who has a fact and not one who has none, B
    /// goes back one page and then closes (fame_checker.c Task_TopMenuHandleInput).
    #[test]
    fn the_list_and_the_facts_move_as_firered_s_do() {
        let rows = vec![row(0, 1), row(1, 0)];
        let slot = |found: bool| Slot { found, place: String::new(), who: String::new(), words: fame::Words { heading: String::new(), pages: vec!["a".into(), "b".into()] } };
        let slots: Vec<Slot> = (0..FACTS).map(|i| slot(i == 0)).collect();
        let mut s = FameScreen::default();
        s.begin(false);
        s.press(Press::Up, &rows, &slots);
        assert_eq!(s.cursor, 0);
        s.press(Press::Down, &rows, &slots);
        s.press(Press::Confirm, &rows, &slots);
        assert_eq!(s.page, Page::List, "a person with no fact has no facts to open");
        s.press(Press::Up, &rows, &slots);
        s.press(Press::Confirm, &rows, &slots);
        assert_eq!((s.page, s.person), (Page::Facts, 0));
        s.press(Press::Right, &rows, &slots);
        s.press(Press::Down, &rows, &slots);
        assert_eq!(s.slot, 4);
        s.press(Press::Left, &rows, &slots);
        s.press(Press::Left, &rows, &slots);
        s.press(Press::Left, &rows, &slots);
        assert_eq!(s.slot, 3, "the row's left end stays");
        s.slot = 0;
        s.press(Press::Confirm, &rows, &slots);
        assert_eq!(s.read, 1, "A turns the page of a fact with two");
        assert!(!s.press(Press::Back, &rows, &slots) && s.page == Page::List);
        s.press(Press::Down, &rows, &slots);
        s.press(Press::Down, &rows, &slots);
        s.press(Press::Down, &rows, &slots);
        assert_eq!(s.cursor, 2, "the cursor stops on CANCEL");
        assert!(s.press(Press::Confirm, &rows, &slots) && !s.open && s.just_closed);
    }
}

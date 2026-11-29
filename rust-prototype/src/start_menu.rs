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

/// A start-menu entry, in FireRed's order (POKéDEX, BAG and the Trainer Card are shown from L3 to L6).
#[allow(dead_code)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Entry {
    Pokedex,
    Pokemon,
    Bag,
    Player,
    Save,
    Option,
    Exit,
}

impl Entry {
    pub fn label(self) -> &'static str {
        match self {
            Entry::Pokedex => "POKéDEX",
            Entry::Pokemon => "POKéMON",
            Entry::Bag => "BAG",
            Entry::Player => "RED",
            Entry::Save => "SAVE",
            Entry::Option => "OPTION",
            Entry::Exit => "EXIT",
        }
    }
    fn icon(self) -> (Icon, Accent) {
        match self {
            Entry::Pokedex => (Icon::Pokedex, Accent::Leaf),
            Entry::Pokemon => (Icon::Pokemon, Accent::Flame),
            Entry::Bag => (Icon::Bag, Accent::Sky),
            Entry::Player => (Icon::Trainer, Accent::Gold),
            Entry::Save => (Icon::Save, Accent::Teal),
            Entry::Option => (Icon::Options, Accent::Slate),
            Entry::Exit => (Icon::Exit, Accent::Flame),
        }
    }
    /// FireRed's help sentence for the entry (strings.c, gStartMenuDesc_*), on one line.
    pub fn help(self) -> &'static str {
        match self {
            Entry::Pokedex => "A device that records POKéMON secrets upon meeting or catching them.",
            Entry::Pokemon => "Check and organize POKéMON that are traveling with you in your party.",
            Entry::Bag => "Equipped with pockets for storing items you bought, received, or found.",
            Entry::Player => "Check your money and other game data.",
            Entry::Save => "Save your game with a complete record of your progress to take a break.",
            Entry::Option => "Adjust various game settings such as text speed, game rules, etc.",
            Entry::Exit => "Go to the title screen or quit the game.",
        }
    }
}

/// The entries shown: FireRed's order, each once it is earned (POKéDEX once the player has it, POKéMON
/// with a team).
impl StartMenu {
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

/// The entries without the POKéDEX.
pub(super) fn entries(has_team: bool) -> Vec<Entry> {
    let mut v = Vec::new();
    if has_team {
        v.push(Entry::Pokemon);
    }
    v.extend([Entry::Bag, Entry::Player, Entry::Save, Entry::Option, Entry::Exit]);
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

/// What a YES to SAVE's question leads to: the overwrite question first when a save exists and it was
/// not asked yet (true), else saving (false).
pub(super) fn ask_overwrite(has_save: bool, overwriting: bool) -> bool {
    has_save && !overwriting
}

/// One press while SAVE's question is asked: the highlighted answer after it (true = YES), and the answer
/// given: Some(true) saves, Some(false) goes back to the menu, None keeps asking.
pub(super) fn ask(yes: bool, p: Press) -> (bool, Option<bool>) {
    match p {
        Press::Up | Press::Down => (!yes, None),
        Press::Choose => (yes, Some(yes)),
        Press::Back => (yes, Some(false)),
        Press::PartyOrder => (yes, None),
    }
}

/// The keyboard on SAVE's question: left, right, up or down move between YES and NO; Space or Enter answers
/// what is highlighted; Esc, Backspace or Shift is NO. (The controller's Menu button arrives as Backspace
/// there, so it never answers YES: gamepad.rs.)
pub(super) fn ask_key(key: KeyCode) -> Option<Press> {
    match key {
        KeyCode::ArrowLeft | KeyCode::KeyA | KeyCode::ArrowUp | KeyCode::KeyW => Some(Press::Up),
        KeyCode::ArrowRight | KeyCode::KeyD | KeyCode::ArrowDown | KeyCode::KeyS => Some(Press::Down),
        KeyCode::Space | KeyCode::Enter => Some(Press::Choose),
        KeyCode::Escape | KeyCode::Backspace | KeyCode::ShiftLeft => Some(Press::Back),
        _ => None,
    }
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

#[derive(Resource, Default)]
pub(super) struct StartMenu {
    pub open: bool,
    /// The entry the cursor was on (kept between openings, as in FireRed).
    last: Option<Entry>,
    cursor: usize,
    back_to: Option<Back>,
    /// Opened or closed this frame: the key that did it must not also act on the field.
    pub just_changed: bool,
    root: Option<Entity>,
    /// What the drawn menu shows; it is drawn again when this changes.
    drawn: Option<String>,
    /// The kinds the portraits were drawn for.
    portrait_keys: Vec<String>,
    portraits_drawn: bool,
    /// Seconds of play not yet counted into the save.
    play_fraction: f32,
    /// SAVE's question is open, with YES (true) or NO highlighted.
    pub asking: Option<bool>,
    /// The question asked is the overwrite one (a save exists).
    pub overwriting: bool,
    /// EXIT's question is open, with this answer highlighted (BL-3060).
    pub leaving: Option<usize>,
}

impl StartMenu {
    /// The highlighted entry (the smokes walk the menu by entry, not by counting presses).
    pub fn current(&self, has_team: bool, has_dex: bool) -> Option<Entry> {
        let list = menu_entries(has_team, has_dex);
        list.get(self.cursor.min(list.len().saturating_sub(1))).copied()
    }
    /// The field leaves the keys alone while the menu is open or changed this frame.
    /// The menu's drawn screen, for the smoke's fit check.
    pub fn root(&self) -> Option<Entity> {
        self.root
    }
    pub fn blocks_field(&self) -> bool {
        self.open || self.just_changed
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
        && s.game.dialogue.is_none()
        && !field.active()
        && !s.game.busy()
}

/// Before the field's input: opens and closes the menu, moves the cursor, acts on a choice, comes back
/// after the Team screen or the settings, and counts play time.
#[allow(clippy::too_many_arguments)]
pub(super) fn controls(
    mut menu: ResMut<StartMenu>,
    keys: Res<ButtonInput<KeyCode>>,
    mut p: ResMut<Preferences>,
    s: Res<Simulation>,
    battle: Res<battle_screen::Screen>,
    field: Res<field_screen::Field>,
    mut session: ResMut<persistence::Session>,
    mut team: ResMut<team_screen::Team>,
    director: Res<super::battle_director::Director>,
    time: Res<Time<Real>>,
    mut bag: ResMut<super::bag_screen::BagScreen>,
    mut card: ResMut<super::trainer_card::TrainerCard>,
    mut dex: ResMut<super::pokedex_screen::PokedexScreen>,
    (boxes, mut title): (Res<super::boxes_screen::BoxesScreen>, ResMut<super::launcher::Launcher>),
) {
    let menu = &mut *menu;
    menu.just_changed = false;
    // Play time (the top-left chip; saved with the game), once a game is under way.
    if !session.state.party.is_empty() {
        menu.play_fraction += time.delta_secs();
        let whole = menu.play_fraction.floor();
        if whole >= 1. {
            session.state.play_seconds = session.state.play_seconds.saturating_add(whole as u64);
            menu.play_fraction -= whole;
        }
    }
    // Back from a screen the menu opened.
    match menu.back_to {
        Some(Back::Team) if !team.open => {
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
    let list = menu_entries(!session.state.party.is_empty(), session.state.events.flag_get(super::pokedex_screen::POKEDEX_FLAG));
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
                    if leave == Leave::Title { title.ask_return() } else { title.ask_quit() }
                }
                None => {}
            }
        }
        return;
    }
    // SAVE's question (ask_key): A, Space or Enter answers what is highlighted; B is NO.
    if let Some(yes) = menu.asking {
        // Q and E (LB and RB) choose the save SAVE writes (the launcher design, H-6; not Left and Right, which
        // move between YES and NO here); FireRed's questions follow.
        let side = keys.get_just_pressed().find_map(|k| match k {
            KeyCode::KeyQ => Some(-1),
            KeyCode::KeyE => Some(1),
            _ => None,
        });
        if let (Some(d), Some(n)) = (side, session.manual()) {
            let count = super::files::MANUAL as i32;
            session.choose_manual(((n as i32 - 1 + d).rem_euclid(count) + 1) as usize);
            menu.overwriting = false;
            return;
        }
        if let Some(pr) = keys.get_just_pressed().find_map(|k| ask_key(*k)) {
            let (yes, answer) = ask(yes, pr);
            menu.asking = Some(yes);
            match answer {
                Some(true) if ask_overwrite(session.has_save(), menu.overwriting) => {
                    menu.overwriting = true;
                    menu.asking = Some(true);
                }
                Some(true) => {
                    // As F5: the line shows in the text box once the menu closes.
                    menu.overwriting = false;
                    let line = session.save_now(&s.game).unwrap_or_else(|e| format!("Could not save: {e}"));
                    session.notice = Some((line, 4.));
                    menu.asking = None;
                    menu.open = false;
                    menu.just_changed = true;
                }
                Some(false) => {
                    menu.asking = None;
                    menu.overwriting = false;
                }
                None => {}
            }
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
            Action::Open(Entry::Option) => {
                menu.open = false;
                menu.just_changed = true;
                p.menu = true;
                p.reset_pending = false;
                menu.back_to = Some(Back::Settings);
            }
            Action::Open(Entry::Save) => menu.asking = Some(true),
            Action::Open(Entry::Exit) => menu.leaving = Some(0),
        }
        break;
    }
}

/// The map's name as the chip shows it ("ROUTE 1").
pub(super) fn place(s: &Simulation) -> String {
    s.world.maps.iter().find(|m| m.id == s.game.map).map_or_else(|| s.game.map.to_uppercase(), |m| m.name.to_uppercase())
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
    let list = menu_entries(!session.state.party.is_empty(), session.state.events.flag_get(super::pokedex_screen::POKEDEX_FLAG));
    let cursor = menu.cursor.min(list.len().saturating_sub(1));
    let pad_ui = pad.shows_pad();
    let state = format!(
        "{cursor} {list:?} {:?} {:?} {} {} {} {} {pad_ui} {}",
        (menu.asking, menu.overwriting, menu.leaving),
        session.manual(),
        session.state.money,
        session.state.play_seconds / 60,
        place(&s),
        portraits.done,
        session.state.party.iter().map(|m| format!("{}:{}:{}:{}", m.species, m.level, m.hp, m.status)).collect::<Vec<_>>().join(",")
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
        .map(|(i, m)| CardInfo {
            name: super::battle_screen::party_name_of(&session.data, m),
            level: m.level,
            hp: m.hp,
            max_hp: m.stats[0],
            gender: gender(&session.data, m),
            status: if m.hp == 0 { Some("FNT") } else { status_word(m.status) },
            portrait: Some(portraits.picture(i)),
            tag: None,
        })
        .collect();
    let time = play_clock(session.state.play_seconds);
    let money = format!("${}", group_thousands(session.state.money));
    use bevy::input::gamepad::GamepadButton as Gb;
    let mut prompts: Vec<(&str, &str)> = match (pad_ui, menu.asking.is_some() || menu.leaving.is_some()) {
        (true, false) => vec![(pad.name(Gb::South), "OK"), (pad.name(Gb::East), "BACK"), (pad.name(Gb::West), "PARTY ORDER")],
        (true, true) => vec![(pad.name(Gb::South), "OK"), (pad.name(Gb::East), "BACK")],
        // On the list Enter closes the menu (it opened it), so OK is Space alone here.
        (false, false) => vec![("Space", "OK"), (super::prompt_keys::BACK, "BACK"), ("T", "PARTY ORDER")],
        (false, true) => vec![(super::prompt_keys::OK, "OK"), (super::prompt_keys::BACK, "BACK")],
    };
    // SAVE's save to write (H-6), when saving is on.
    let switch = if pad_ui { format!("{} / {}", pad.name(Gb::LeftTrigger), pad.name(Gb::RightTrigger)) } else { "Q / E".into() };
    if menu.asking.is_some() && session.manual().is_some() {
        prompts.insert(1, (switch.as_str(), "SAVE"));
    }
    let help = list.get(cursor).map_or("", |e| e.help());
    // SAVE's box: the manual save it writes and what that save holds now.
    let save_box = menu.asking.and(session.manual()).map(|n| {
        let slot = super::files::Slot::Manual(n);
        let card = super::files::card(&session.folder(), slot, &s.world);
        let holds = match &card {
            super::files::Card::Empty => "NO SAVE".to_string(),
            _ => super::launcher::summary(slot, &card),
        };
        let st = &session.state;
        let badges = (0..8u16).filter(|i| st.events.flag_get(super::trainer_card::FIRST_BADGE_FLAG + i)).count();
        let pokedex = usize::from(st.pokedex.count(true, st.national_pokedex_enabled()));
        (slot.name(), holds, save_facts(badges, pokedex, st.play_seconds))
    });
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
                    parts::menu_button(m, &kit, e.label(), icon, accent, i == cursor, Accent::Flame);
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
            // SAVE's question, in the middle of the space left of the menu column, so it never covers the
            // highlighted SAVE row (Fable's review).
            if let Some(yes) = menu.asking {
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
                        // The save SAVE writes, with arrows, and what it holds now (H-6).
                        if let Some((name, holds, facts)) = &save_box {
                            parts::panel(col, Node { width: px(t::DIALOG_W), flex_direction: FlexDirection::Column, align_items: AlignItems::Center, padding: UiRect::all(px(t::PANEL_PAD)), row_gap: px(4.), ..default() }, |b| {
                                b.spawn(kit.text(t::ROW_NAME, format!("‹  {name}  ›"), t::INK));
                                // FireRed's box beside its question: this game's player, badges, Pokédex and
                                // time (BL-3025 point 6), then what the save holds now.
                                b.spawn(Node { width: percent(100.), flex_direction: FlexDirection::Column, row_gap: px(2.), padding: UiRect::vertical(px(6.)), ..default() }).with_children(|rows| {
                                    for (label, value) in facts {
                                        rows.spawn(Node { width: percent(100.), justify_content: JustifyContent::SpaceBetween, ..default() }).with_children(|r| {
                                            r.spawn(kit.text(t::BODY, *label, t::INK_SOFT));
                                            r.spawn(kit.text(t::BODY, value.clone(), t::INK));
                                        });
                                    }
                                });
                                b.spawn(kit.text(t::BODY_SMALL, holds.clone(), t::INK_SOFT));
                            });
                        }
                        parts::dialog(col, &kit, if menu.overwriting { OVERWRITE_QUESTION } else { SAVE_QUESTION }, yes, None, Accent::Teal);
                    });
                });
            }
        })
        .id();
    menu.root = Some(root);
}

/// FireRed's facts beside SAVE's question, for the game being saved: PLAYER, BADGES, POKéDEX, TIME.
pub(super) fn save_facts(badges: usize, pokedex: usize, play_seconds: u64) -> Vec<(&'static str, String)> {
    vec![("PLAYER", "RED".into()), ("BADGES", badges.to_string()), ("POKéDEX", pokedex.to_string()), ("TIME", play_clock(play_seconds))]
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
) {
    if sheet.active() {
        return;
    }
    // By kind, whatever the player named them (a nickname is not a model).
    let keys: Vec<String> = session.state.party.iter().map(|m| models::species_key(&session.data, m.species)).collect();
    // Drawn once even with no team yet: RED's picture for the Trainer Card comes with the set.
    if keys == menu.portrait_keys && menu.portraits_drawn && !portraits.redraw {
        return;
    }
    let Some(catalog) = catalog else { return };
    portraits.draw(&mut c, &mut images, &server, &catalog, &keys, &parts_q);
    menu.portrait_keys = keys;
    menu.portraits_drawn = true;
}

/// FireRed's battle-box word for a status (D-51).
pub(super) fn status_word(status: u32) -> Option<&'static str> {
    if status & 7 != 0 {
        Some("SLP")
    } else if status & (1 << 3) != 0 || status & (1 << 7) != 0 {
        Some("PSN")
    } else if status & (1 << 4) != 0 {
        Some("BRN")
    } else if status & (1 << 5) != 0 {
        Some("FRZ")
    } else if status & (1 << 6) != 0 {
        Some("PAR")
    } else {
        None
    }
}

/// 1240 -> "1,240".
pub(super) fn group_thousands(n: u32) -> String {
    let s = n.to_string();
    let mut out = String::new();
    for (i, ch) in s.chars().enumerate() {
        if i > 0 && (s.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(ch);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// D-185 (BL-3067): the menu's entries and SAVE's YES / NO are in capitals, as FireRed has them.
    #[test]
    fn entries_are_in_capitals() {
        let all = [Entry::Pokedex, Entry::Pokemon, Entry::Bag, Entry::Player, Entry::Save, Entry::Option, Entry::Exit];
        for e in all {
            assert!(!e.label().chars().any(|c| c.is_ascii_lowercase()), "{:?}", e.label());
        }
    }

    /// FireRed's box beside SAVE's question (BL-3025 point 6): the game being saved, in FireRed's order.
    #[test]
    fn save_s_box_shows_firered_s_four_facts() {
        let f = save_facts(2, 15, 3 * 3600 + 42 * 60 + 9);
        let want: Vec<(&str, String)> = vec![("PLAYER", "RED".into()), ("BADGES", "2".into()), ("POKéDEX", "15".into()), ("TIME", "3:42".into())];
        assert_eq!(f, want);
    }

    /// BL-3060 (D-178): EXIT asks; A takes the highlighted answer, B is CANCEL, up and down wrap.
    #[test]
    fn exit_asks_title_quit_or_cancel() {
        let e = entries(true);
        assert_eq!(press(&e, 5, Press::Choose), (5, Action::Open(Entry::Exit)), "EXIT asks instead of closing");
        assert_eq!(press(&e, 5, Press::Back), (5, Action::Close), "B still just closes the menu");
        assert_eq!(leave_press(0, Press::Choose), (0, Some(Leave::Title)));
        assert_eq!(leave_press(0, Press::Down), (1, None));
        assert_eq!(leave_press(1, Press::Choose), (1, Some(Leave::Quit)));
        assert_eq!(leave_press(2, Press::Choose), (2, Some(Leave::Stay)));
        assert_eq!(leave_press(0, Press::Up), (2, None));
        assert_eq!(leave_press(1, Press::Back), (1, Some(Leave::Stay)));
    }

    #[test]
    fn entries_appear_in_firered_order_once_earned() {
        // BL-2871 test 2: no POKéMON before a team.
        assert_eq!(entries(false), vec![Entry::Bag, Entry::Player, Entry::Save, Entry::Option, Entry::Exit]);
        assert_eq!(entries(true), vec![Entry::Pokemon, Entry::Bag, Entry::Player, Entry::Save, Entry::Option, Entry::Exit]);
    }

    #[test]
    fn the_navigation_table_moves_wraps_opens_and_goes_back() {
        // BL-2871 test 1: every press leads where the design says; back always closes.
        let e = entries(true);
        assert_eq!(press(&e, 0, Press::Up), (5, Action::Stay));
        assert_eq!(press(&e, 5, Press::Down), (0, Action::Stay));
        assert_eq!(press(&e, 0, Press::Choose), (0, Action::Open(Entry::Pokemon)));
        assert_eq!(press(&e, 1, Press::Choose), (1, Action::Open(Entry::Bag)));
        assert_eq!(press(&e, 2, Press::Choose), (2, Action::Open(Entry::Player)));
        assert_eq!(press(&e, 3, Press::Choose), (3, Action::Open(Entry::Save)));
        assert_eq!(press(&e, 4, Press::Choose), (4, Action::Open(Entry::Option)));
        assert_eq!(press(&e, 5, Press::Choose), (5, Action::Open(Entry::Exit)));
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
        for e in [Entry::Pokedex, Entry::Pokemon, Entry::Bag, Entry::Player, Entry::Save, Entry::Option, Entry::Exit] {
            assert!(!e.help().is_empty() && !e.label().is_empty());
        }
        assert_eq!(Entry::Pokemon.help(), "Check and organize POKéMON that are traveling with you in your party.");
        assert_eq!(group_thousands(1240), "1,240");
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
        assert!(ask_overwrite(true, false));
        assert!(!ask_overwrite(true, true));
        assert!(!ask_overwrite(false, false));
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

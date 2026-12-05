//! The boxes (BL-3011; design 0.6.0-growing-team section 4): one screen, the party on the left and the
//! shown box as a 6 by 5 grid on the right, one field for the cursor (left of the grid's first column is the
//! party). A on a Pokémon: MOVE, WITHDRAW (in a box) or DEPOSIT (in the party), CANCEL. MOVE picks it up;
//! A puts it down on an empty place or swaps it with the one there; B puts it back; LB / RB (Q / E) change
//! the box, also while one is held. B with nothing held goes back to the POKéMON screen. The last Pokémon
//! that can fight never leaves the party, a full party refuses WITHDRAW and a full box DEPOSIT, with
//! FireRed's lines. Opened from the POKéMON screen (Y, or X on the keyboard), the boxes keep a Pokémon's
//! HP, status and PP (N-4); the Pokémon Center's PC, FireRed's way, comes with its own step.
use super::persistence::Session;
use super::ui_icons::{Icon, Icons};
use super::ui_parts::{self as parts, CardInfo, CardState, Kit};
use super::ui_tokens::{self as t, Accent, Fonts};
use bevy::input::gamepad::GamepadButton as Gb;
use bevy::prelude::*;
use firered_native_prototype::core::{Data, State, BoxRefusal, IN_BOX_COUNT, TOTAL_BOXES_COUNT};

const COLS: usize = 6;
const ROWS: usize = 5;
const PARTY: usize = 6;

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
pub(super) fn actions(at: Place) -> [&'static str; 3] {
    match at {
        Place::Party(_) => ["MOVE", "DEPOSIT", "CANCEL"],
        Place::Box(_) => ["MOVE", "WITHDRAW", "CANCEL"],
    }
}

/// FireRed's line for a refusal (strings.c).
pub(super) fn refusal_line(r: BoxRefusal) -> &'static str {
    match r {
        BoxRefusal::LastFighter => "That's your last POKéMON!",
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
    /// The boxes keep HP, status and PP (opened from the menu, N-4).
    pub keep: bool,
    pub root: Option<Entity>,
    drawn: Option<String>,
    pub shown: Shown,
}

impl Default for BoxesScreen {
    fn default() -> Self {
        Self { open: false, just_closed: false, box_id: 0, cursor: Place::Party(0), held: None, actions: None, line: None, keep: true, root: None, drawn: None, shown: Shown::default() }
    }
}

impl BoxesScreen {
    pub fn blocks_field(&self) -> bool {
        self.open || self.just_closed
    }
    pub fn open_from_menu(&mut self) {
        self.open_keeping(true);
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
    }
    Ok(())
}

/// The keys: they do nothing while the screen is shut.
pub(super) fn controls(mut screen: ResMut<BoxesScreen>, mut session: ResMut<Session>, keys: Res<ButtonInput<KeyCode>>) {
    let screen = &mut *screen;
    screen.just_closed = false;
    if !screen.open {
        return;
    }
    let pressed = |k: &[KeyCode]| k.iter().any(|k| keys.just_pressed(*k));
    let choose = pressed(&[KeyCode::Space, KeyCode::Enter]);
    let back = pressed(&[KeyCode::ShiftLeft, KeyCode::Backspace, KeyCode::Escape]);
    if screen.line.is_some() {
        if choose || back {
            screen.line = None;
        }
        return;
    }
    if let Some(sel) = screen.actions {
        let n = 3;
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
            screen.open = false;
            screen.just_closed = true;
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

/// A (or ENTER) with no line showing: the one path for choosing an action, putting down, or opening the
/// action list. The keyboard and the gamepad both reach it through the same keys.
fn press_a(screen: &mut BoxesScreen, data: &Data, state: &mut State) -> Result<(), String> {
    if let Some(sel) = screen.actions.take() {
        let (box_id, at) = (screen.box_id, screen.cursor);
        let result = match (sel, at) {
            (0, _) => {
                screen.held = Some((box_id, at));
                Ok(None)
            }
            (1, Place::Party(i)) => state.deposit(data, i, box_id, screen.keep).map(Result::err),
            (1, Place::Box(k)) => state.withdraw(data, box_id, k, screen.keep).map(Result::err),
            _ => Ok(None),
        };
        if let Some(r) = result? {
            super::sound_device::ask("menu.refuse");
            screen.line = Some(refusal_line(r).to_string());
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
    portraits: Res<super::portraits::Portraits>,
    (fonts, icons, server): (Option<Res<Fonts>>, Option<Res<Icons>>, Res<AssetServer>),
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
    let data = &session.data;
    let st = &session.state;
    let name_of = |m: &firered_native_prototype::core::Pokemon| super::battle_screen::party_name_of(data, m);
    let boxed_name = |b: &firered_native_prototype::core::BoxPokemon| if b.is_egg { "EGG".to_string() } else { b.nickname.clone().unwrap_or_else(|| super::team_screen::species_name(data, b.species)) };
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
        actions: screen.actions.map(|sel| (actions(screen.cursor).iter().map(|s| s.to_string()).collect(), sel)),
        line: screen.line.clone().unwrap_or_default(),
        prompts,
    };
    let state = format!("{shown:?} {}", portraits.done);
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
                            portrait: Some(portraits.picture(i)),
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
                                        let picture = shown_box[k].as_ref().map(|b| portraits.of_kind(&server, &if b.is_egg { "egg".to_string() } else { super::models::box_pokemon_key(data, b) }));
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
                            if let Some((labels, sel)) = &shown.actions {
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
            let help = if shown.line.is_empty() { "Move POKéMON between your party and the BOXES.".to_string() } else { shown.line.clone() };
            parts::help_line(root, &kit, &help);
            let pr: Vec<(&str, &str)> = shown.prompts.iter().map(|(g, a)| (g.as_str(), a.as_str())).collect();
            parts::prompt_bar(root, &kit, &pr);
        })
        .id();
    screen.root = Some(root);
    screen.shown = shown;
}

#[cfg(test)]
mod tests {
    use super::*;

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
        assert_eq!(actions(Place::Party(0))[1], "DEPOSIT");
        assert_eq!(actions(Place::Box(0))[1], "WITHDRAW");
        assert_eq!(refusal_line(BoxRefusal::LastFighter), "That's your last POKéMON!");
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
        assert!(s.held.is_none() && st.storage.boxes[0][3].is_some(), "put back on its own place");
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
}

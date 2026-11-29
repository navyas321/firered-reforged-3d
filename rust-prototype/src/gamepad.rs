//! Controller support through gilrs (Windows.Gaming.Input on Windows).
//!
//! Every screen in this prototype reads `ButtonInput<KeyCode>`, so a controller is translated into
//! the same keys, chosen by what is on screen (walking, dialogue, script choice, starter pick,
//! settings, battle). Keyboard and mouse keep working unchanged.
//!
//! Ownership: the controller and the physical keyboard share Bevy's single `ButtonInput<KeyCode>`.
//! A key is only released when NEITHER side still holds it, and a pad-held key that Bevy dropped
//! (physical key-up of the same key, or window focus loss) is put back without a new press edge.
//! A button keeps the keys it pressed until it is released, so a press never leaks into the next
//! screen: holding Y while a battle opens does not pick move 4.
//!
//! Prompts: while a controller is the last input used, every on-screen prompt that names a
//! keyboard key names the matching controller button instead (Xbox or PlayStation names). Which device
//! is in use, and what happens to keyboard and mouse input that arrives while the controller is in use
//! (software that mirrors a controller as keyboard and mouse), is decided in input_gate (BL-2952, D-47).
use bevy::input::ButtonState;
use bevy::input::gamepad::{Gamepad, GamepadButton};
use bevy::input::keyboard::{KeyboardFocusLost, KeyboardInput};
use bevy::input::mouse::AccumulatedMouseMotion;
use bevy::prelude::*;
use bevy::window::PrimaryWindow;
use std::collections::{HashMap, HashSet};

use super::input_gate::{self, Act, Event, Gate, PadReading};
use super::{Preferences, Simulation, battle_screen, field_screen, persistence, slice_start};

/// Stick deflection that counts as a direction press, and the lower level that releases it.
const PRESS: f32 = 0.5;
const RELEASE: f32 = 0.35;
/// Right-stick deadzone for camera look.
const LOOK_DEADZONE: f32 = 0.18;
/// Settings rows reachable with the D-pad: the key the settings menu already reads, and its label.
/// The two-press save reset (R) is left keyboard-only on purpose.
pub(super) const MENU_ROWS: [(KeyCode, &str); 24] = [
    (KeyCode::Digit1, "Camera rotation"),
    (KeyCode::Digit2, "Smooth movement"),
    (KeyCode::Digit3, "Third-person camera"),
    (KeyCode::Digit4, "Diagonal grid movement"),
    (KeyCode::Digit5, "Free movement"),
    (KeyCode::Digit6, "FireRed tile textures"),
    (KeyCode::Digit7, "Music"),
    (KeyCode::Digit8, "Rival battle shortcut"),
    (KeyCode::Digit9, "Save"),
    (KeyCode::Digit0, "Map events and signs"),
    (KeyCode::KeyN, "Wild Pokemon in tall grass"),
    (KeyCode::KeyJ, "Wild Pokemon walk around (off: hidden)"),
    (KeyCode::KeyV, "Red's Let's Go model"),
    (KeyCode::KeyM, "People and cutscenes"),
    (KeyCode::KeyA, "Character animations"),
    (KeyCode::KeyT, "Trainer models"),
    (KeyCode::KeyP, "Pokemon models"),
    (KeyCode::KeyL, "Let's Go scenery"),
    (KeyCode::KeyK, "Effects"),
    (KeyCode::KeyY, "Quick start"),
    (KeyCode::KeyG, "3D battle stage"),
    (KeyCode::KeyH, "Let's Go shading"),
    (KeyCode::KeyF, "Fullscreen"),
    // An action, not a switch (BL-2926): takes you to the last place you healed, free of charge.
    (KeyCode::KeyU, "I'm stuck: back to last heal"),
];
/// Settings rows that do something once instead of switching on and off: no ON / OFF is shown.
pub(super) const ACTION_ROWS: [KeyCode; 2] = [KeyCode::Digit9, KeyCode::KeyU];

/// Battle move slots 1-4 in controller order.
pub(super) const MOVE_BUTTONS: [GamepadButton; 4] =
    [GamepadButton::South, GamepadButton::East, GamepadButton::West, GamepadButton::North];

const BUTTONS: [GamepadButton; 16] = [
    GamepadButton::South,
    GamepadButton::East,
    GamepadButton::North,
    GamepadButton::West,
    GamepadButton::LeftTrigger,
    GamepadButton::RightTrigger,
    GamepadButton::LeftTrigger2,
    GamepadButton::RightTrigger2,
    GamepadButton::Select,
    GamepadButton::Start,
    GamepadButton::LeftThumb,
    GamepadButton::RightThumb,
    GamepadButton::DPadUp,
    GamepadButton::DPadDown,
    GamepadButton::DPadLeft,
    GamepadButton::DPadRight,
];

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
enum Dir {
    Up,
    Down,
    Left,
    Right,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
enum Source {
    Button(GamepadButton),
    Stick(Dir),
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Ctx {
    Menu,
    Battle { over: bool },
    /// The battle's team chooser (D-42): D-pad and A pick, B goes back.
    BattleTeam,
    /// SAVE's question in the start menu: D-pad moves, A answers, B and Menu go back (Menu never answers YES).
    SaveQuestion,
    /// The start menu (BL-2977): D-pad moves, A chooses, B closes, X party order, Menu closes.
    StartMenu,
    Choice,
    Dialogue,
    Starter,
    Field,
}

/// Which button names to show.
#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub(super) enum Style {
    #[default]
    Xbox,
    PlayStation,
}

#[derive(Resource, Default)]
pub(super) struct Pad {
    /// At least one controller is connected.
    pub connected: bool,
    /// The controller was the last input used, so prompts name controller buttons.
    pub active: bool,
    /// Button names for the controller last used.
    pub style: Style,
    /// Right-stick look, already deadzoned; zero outside walking.
    pub look: Vec2,
    /// Highlighted settings row (index into MENU_ROWS).
    pub row: usize,
    held: HashMap<(Entity, Source), Vec<KeyCode>>,
    sticks: HashMap<Entity, [bool; 4]>,
    /// Keys the physical keyboard currently holds (from real KeyboardInput messages only).
    physical: HashSet<KeyCode>,
    /// Outside battle View is a gesture: tap = F1 (text box), hold = F12 (fullscreen).
    /// When the current press started (seconds), and whether its hold already fired.
    view_since: Option<f32>,
    view_fired: bool,
    /// L3 held for game speed (D-24): when the hold started, and whether it already fired.
    speed_since: Option<f32>,
    speed_fired: bool,
    /// Which device is in use, and keyboard and mouse input held back or dropped (BL-2952, D-47).
    gate: Gate,
    /// The input trail file (D-47 rule 5), opened on the first line to write, and lines written to it
    /// this session.
    trail: Option<std::fs::File>,
    trail_lines: usize,
    /// One-frame mouse presses (a held-back click released before it acted), released next frame.
    mouse_pulse: Vec<MouseButton>,
    /// One-frame key presses (the View gesture) released on the next frame.
    pulse: Vec<KeyCode>,
}

impl Pad {
    /// Prompts should name controller buttons rather than keyboard keys.
    pub fn shows_pad(&self) -> bool {
        self.active && self.connected
    }
    /// On-screen name of a controller button for the controller in use.
    pub fn name(&self, b: GamepadButton) -> &'static str {
        button_name(self.style, b)
    }
}

pub(super) fn button_name(style: Style, b: GamepadButton) -> &'static str {
    use GamepadButton as B;
    match (style, b) {
        (_, B::DPadUp | B::DPadDown | B::DPadLeft | B::DPadRight) => "D-pad",
        (Style::PlayStation, B::South) => "Cross",
        (Style::PlayStation, B::East) => "Circle",
        (Style::PlayStation, B::West) => "Square",
        (Style::PlayStation, B::North) => "Triangle",
        (Style::PlayStation, B::LeftTrigger) => "L1",
        (Style::PlayStation, B::RightTrigger) => "R1",
        (Style::PlayStation, B::LeftTrigger2) => "L2",
        (Style::PlayStation, B::RightTrigger2) => "R2",
        (Style::PlayStation, B::Select) => "Create",
        (Style::PlayStation, B::Start) => "Options",
        (Style::PlayStation, B::LeftThumb) => "L3",
        (Style::PlayStation, B::RightThumb) => "R3",
        (_, B::South) => "A",
        (_, B::East) => "B",
        (_, B::West) => "X",
        (_, B::North) => "Y",
        (_, B::LeftTrigger) => "LB",
        (_, B::RightTrigger) => "RB",
        (_, B::LeftTrigger2) => "LT",
        (_, B::RightTrigger2) => "RT",
        (_, B::Select) => "View",
        (_, B::Start) => "Menu",
        (_, B::LeftThumb) => "LS",
        (_, B::RightThumb) => "RS",
        _ => "?",
    }
}

fn dir_of(source: Source) -> Option<Dir> {
    match source {
        Source::Stick(d) => Some(d),
        Source::Button(GamepadButton::DPadUp) => Some(Dir::Up),
        Source::Button(GamepadButton::DPadDown) => Some(Dir::Down),
        Source::Button(GamepadButton::DPadLeft) => Some(Dir::Left),
        Source::Button(GamepadButton::DPadRight) => Some(Dir::Right),
        _ => None,
    }
}

fn arrow(d: Dir) -> KeyCode {
    match d {
        Dir::Up => KeyCode::ArrowUp,
        Dir::Down => KeyCode::ArrowDown,
        Dir::Left => KeyCode::ArrowLeft,
        Dir::Right => KeyCode::ArrowRight,
    }
}

/// Keys a newly pressed controller input stands for on the current screen.
fn keys_for(ctx: Ctx, source: Source, battle_slice: bool, row: &mut usize) -> Vec<KeyCode> {
    use GamepadButton as B;
    if let Some(d) = dir_of(source) {
        return dir_keys(ctx, d, row);
    }
    let Source::Button(button) = source else {
        return vec![];
    };
    // Menu opens and closes the start menu where you can walk (Enter on the keyboard, BL-2977); elsewhere
    // it keeps its old job (the settings).
    if button == B::Start {
        return vec![match ctx {
            Ctx::Field | Ctx::StartMenu => KeyCode::Enter,
            Ctx::SaveQuestion => KeyCode::Backspace,
            _ => KeyCode::Tab,
        }];
    }
    match ctx {
        Ctx::Menu => match button {
            B::South => vec![MENU_ROWS[*row % MENU_ROWS.len()].0],
            // Tab closes settings without the dialogue-cancel side effect Escape can have.
            B::East => vec![KeyCode::Tab],
            _ => vec![],
        },
        Ctx::Battle { over } => match button {
            B::South if over => vec![KeyCode::Escape],
            B::South => vec![KeyCode::Digit1],
            B::East => vec![KeyCode::Digit2],
            B::West => vec![KeyCode::Digit3],
            B::North => vec![KeyCode::Digit4],
            B::LeftTrigger => vec![KeyCode::KeyC],
            B::RightTrigger => vec![KeyCode::Digit5],
            B::RightTrigger2 => vec![KeyCode::Digit6],
            B::RightThumb => vec![KeyCode::KeyR],
            B::Select => vec![KeyCode::Escape],
            _ => vec![],
        },
        Ctx::SaveQuestion => match button {
            B::South => vec![KeyCode::Space],
            B::East => vec![KeyCode::Backspace],
            _ => vec![],
        },
        Ctx::StartMenu => match button {
            B::South => vec![KeyCode::Space],
            B::East => vec![KeyCode::Backspace],
            B::West => vec![KeyCode::KeyT],
            _ => vec![],
        },
        Ctx::BattleTeam => match button {
            B::South => vec![KeyCode::Space],
            B::East => vec![KeyCode::ShiftLeft],
            _ => vec![],
        },
        Ctx::Choice => match button {
            B::South => vec![KeyCode::Digit1],
            B::East => vec![KeyCode::Digit2],
            _ => vec![],
        },
        Ctx::Dialogue => match button {
            B::South | B::East => vec![KeyCode::Space],
            _ => vec![],
        },
        Ctx::Starter | Ctx::Field => match button {
            // Starter pick: X / Y / B sit left / top / right, like the 1 / 2 / 3 order on screen.
            B::West if ctx == Ctx::Starter => vec![KeyCode::Digit1],
            B::North if ctx == Ctx::Starter => vec![KeyCode::Digit2],
            B::East if ctx == Ctx::Starter => vec![KeyCode::Digit3],
            B::South => vec![KeyCode::Space],
            B::East => vec![KeyCode::ShiftLeft],
            // The Team screen (T7, D-40); on it, B (Shift) puts back or closes and X closes again.
            B::West => vec![KeyCode::KeyT],
            B::North if battle_slice => vec![KeyCode::KeyB],
            B::LeftTrigger => vec![KeyCode::KeyQ],
            B::RightTrigger => vec![KeyCode::KeyE],
            B::RightThumb => vec![KeyCode::KeyR],
            // L3 changes game speed only when held (hold gesture in translate(), D-24): pushing the
            // stick in while walking clicks it.
            // View is the tap/hold gesture handled in translate(): nothing on press.
            _ => vec![],
        },
    }
}

/// How long L3 must be held to change the game speed (D-24); a click does nothing.
pub(super) const SPEED_HOLD_SECS: f32 = 0.5;

/// The L3 hold for game speed: true once per hold, when it has lasted SPEED_HOLD_SECS.
fn speed_hold(since: &mut Option<f32>, fired: &mut bool, held: bool, now: f32) -> bool {
    if !held {
        *since = None;
        *fired = false;
        return false;
    }
    let t0 = *since.get_or_insert(now);
    if !*fired && now - t0 >= SPEED_HOLD_SECS {
        *fired = true;
        return true;
    }
    false
}

/// How long View must be held (outside battle) to switch fullscreen instead of the text box.
pub(super) const VIEW_HOLD_SECS: f32 = 0.7;

/// The View gesture outside battle. `pressed_now` is true on the frame View goes down; `held` while
/// it stays down. Returns the key to tap this frame: F12 once the hold passes VIEW_HOLD_SECS,
/// or F1 on a release before that. A press that began in battle (where View leaves the battle)
/// arms nothing.
fn view_gesture(since: &mut Option<f32>, fired: &mut bool, pressed_now: bool, held: bool, in_battle: bool, now: f32) -> Option<KeyCode> {
    if pressed_now && !in_battle {
        *since = Some(now);
        *fired = false;
    }
    match (*since, held) {
        (Some(t0), true) if !*fired && now - t0 >= VIEW_HOLD_SECS => {
            *fired = true;
            Some(KeyCode::F12)
        }
        (Some(_), false) => {
            *since = None;
            (!*fired).then_some(KeyCode::F1)
        }
        _ => None,
    }
}

fn dir_keys(ctx: Ctx, d: Dir, row: &mut usize) -> Vec<KeyCode> {
    match ctx {
        Ctx::Menu => {
            let n = MENU_ROWS.len();
            *row = menu_move(*row, n, d);
            vec![]
        }
        Ctx::Battle { .. } => vec![],
        _ => vec![arrow(d)],
    }
}

/// The settings cursor after one step. The list shows in two columns (left: rows 0..half, right:
/// the rest, side by side), so up/down walk the list and left/right jump to the row beside it in
/// the other column, keeping the line; the left column's extra last row maps to the right's last.
fn menu_move(row: usize, n: usize, d: Dir) -> usize {
    let row = row % n;
    let half = n.div_ceil(2);
    match d {
        Dir::Up => (row + n - 1) % n,
        Dir::Down => (row + 1) % n,
        Dir::Left | Dir::Right if row < half => (row + half).min(n - 1),
        Dir::Left | Dir::Right => row - half,
    }
}

/// What a settings key is called on screen.
fn key_label(key: KeyCode) -> &'static str {
    match key {
        KeyCode::Digit1 => "1",
        KeyCode::Digit2 => "2",
        KeyCode::Digit3 => "3",
        KeyCode::Digit4 => "4",
        KeyCode::Digit5 => "5",
        KeyCode::Digit6 => "6",
        KeyCode::Digit7 => "7",
        KeyCode::Digit8 => "8",
        KeyCode::Digit9 => "9",
        KeyCode::Digit0 => "0",
        KeyCode::KeyV => "V",
        KeyCode::KeyN => "N",
        KeyCode::KeyJ => "J",
        KeyCode::KeyM => "M",
        KeyCode::KeyA => "A",
        KeyCode::KeyT => "T",
        KeyCode::KeyP => "P",
        KeyCode::KeyL => "L",
        KeyCode::KeyK => "K",
        KeyCode::KeyY => "Y",
        KeyCode::KeyG => "G",
        KeyCode::KeyH => "H",
        KeyCode::KeyF => "F",
        KeyCode::KeyU => "U",
        _ => "?",
    }
}

fn context(
    p: &Preferences,
    s: &Simulation,
    battle: &battle_screen::Screen,
    field: &field_screen::Field,
    session: &persistence::Session,
    menu: &super::start_menu::StartMenu,
) -> Ctx {
    if p.menu {
        Ctx::Menu
    } else if menu.open && menu.asking.is_some() {
        Ctx::SaveQuestion
    } else if menu.open {
        Ctx::StartMenu
    } else if battle.active && (battle.team.is_some() || !battle.learn.is_empty()) {
        Ctx::BattleTeam
    } else if battle.active {
        Ctx::Battle { over: battle.battle.winner.is_some() }
    } else if field.active() && field.wants_choice() {
        Ctx::Choice
    } else if session.question.is_some() {
        // The start question (save or recovery point): A / B answer 1 / 2.
        Ctx::Choice
    } else if field.active() || s.game.dialogue.is_some() {
        Ctx::Dialogue
    } else if slice_start::needs_starter(p, session) {
        Ctx::Starter
    } else {
        Ctx::Field
    }
}

/// PreUpdate, after Bevy's input systems: turn controller state into key presses for this frame.
/// `--ignore-controllers`: the game reads no controller at all. tools/run-smoke.ps1 passes it to every
/// smoke but the controller smoke, so a controller on the test PC (a real one, or a streaming host's
/// virtual one) can never change a test's result.
pub(super) fn controllers_ignored() -> bool {
    static IGNORED: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *IGNORED.get_or_init(|| std::env::args().any(|a| a == "--ignore-controllers"))
}

pub(super) fn translate(
    pads: Query<(Entity, &Gamepad)>,
    mut keys: ResMut<ButtonInput<KeyCode>>,
    mut pad: ResMut<Pad>,
    state: (Res<Preferences>, Res<Simulation>, Res<battle_screen::Screen>, Res<field_screen::Field>, Res<persistence::Session>, Res<super::start_menu::StartMenu>),
    mut keyboard: MessageReader<KeyboardInput>,
    mut focus_lost: MessageReader<KeyboardFocusLost>,
    mut mouse: (ResMut<ButtonInput<MouseButton>>, ResMut<AccumulatedMouseMotion>),
    (window, time): (Query<&Window, With<PrimaryWindow>>, Res<Time>),
) {
    let (p, s, battle, field, session, menu) = state;
    let pad = &mut *pad;
    pad.connected = !pads.is_empty() && !controllers_ignored();
    let ctx = context(&p, &s, &battle, &field, &session, &menu);
    // Last frame's one-frame gesture keys go back up (unless something else really holds them).
    for key in std::mem::take(&mut pad.pulse) {
        if !pad.held.values().any(|v| v.contains(&key)) && !pad.physical.contains(&key) {
            keys.release(key);
        }
    }
    for button in std::mem::take(&mut pad.mouse_pulse) {
        mouse.0.release(button);
    }

    // Physical keyboard state, from real key events only (synthetic presses never create them).
    let mut events: Vec<Event> = Vec::new();
    for ev in keyboard.read() {
        match ev.state {
            ButtonState::Pressed => {
                pad.physical.insert(ev.key_code);
                events.push(Event::KeyDown { key: ev.key_code, repeat: ev.repeat });
            }
            ButtonState::Released => {
                pad.physical.remove(&ev.key_code);
                events.push(Event::KeyUp(ev.key_code));
            }
        }
    }
    if focus_lost.read().count() > 0 {
        pad.physical.clear();
        pad.gate.focus_lost();
    }
    let focused = window.iter().next().is_some_and(|w| w.focused);
    events.extend(mouse.0.get_just_pressed().map(|b| Event::ButtonDown(*b)));
    events.extend(mouse.0.get_just_released().map(|b| Event::ButtonUp(*b)));
    if focused && mouse.1.delta != Vec2::ZERO {
        events.push(Event::Motion(mouse.1.delta.length()));
    }

    let mut down: HashSet<(Entity, Source)> = HashSet::new();
    let mut look = Vec2::ZERO;
    let mut look_style = None;
    let mut reading = PadReading::default();
    for (entity, gamepad) in pads.iter().filter(|_| !controllers_ignored()) {
        // The raw controller for input_gate: buttons, analog triggers and both sticks.
        reading.buttons |= BUTTONS.iter().any(|b| !matches!(b, GamepadButton::LeftTrigger2 | GamepadButton::RightTrigger2) && gamepad.pressed(*b));
        for t in [GamepadButton::LeftTrigger2, GamepadButton::RightTrigger2] {
            reading.trigger = reading.trigger.max(gamepad.get(t).unwrap_or(0.));
        }
        // Each stick with the deflection the game acts on it from: walking, and turning the camera.
        reading.sticks.extend([(gamepad.left_stick(), RELEASE), (gamepad.right_stick(), LOOK_DEADZONE)]);
        for button in BUTTONS {
            if gamepad.pressed(button) {
                down.insert((entity, Source::Button(button)));
            }
        }
        let stick = gamepad.left_stick();
        let was = pad.sticks.get(&entity).copied().unwrap_or([false; 4]);
        let now = [
            stick.y > PRESS || (was[0] && stick.y > RELEASE),
            -stick.y > PRESS || (was[1] && -stick.y > RELEASE),
            -stick.x > PRESS || (was[2] && -stick.x > RELEASE),
            stick.x > PRESS || (was[3] && stick.x > RELEASE),
        ];
        pad.sticks.insert(entity, now);
        for (on, d) in now.into_iter().zip([Dir::Up, Dir::Down, Dir::Left, Dir::Right]) {
            if on {
                down.insert((entity, Source::Stick(d)));
            }
        }
        let r = gamepad.right_stick();
        if r.length() > LOOK_DEADZONE {
            look += r;
            look_style = Some(style_of(gamepad));
        }
    }
    pad.sticks.retain(|e, _| pads.contains(*e));
    pad.look = if matches!(ctx, Ctx::Field | Ctx::Starter) { look.clamp_length_max(1.0) } else { Vec2::ZERO };
    // Keyboard and mouse input against the controller (BL-2952, D-47): dropped while the controller is in
    // use, held back for a moment while it rests on controller prompts, acting at once on keyboard prompts.
    let out = pad.gate.step(time.elapsed_secs(), pad.connected, &reading, &events);
    for key in &out.drop_keys {
        if !pad.held.values().any(|v| v.contains(key)) {
            keys.reset(*key);
        }
        pad.physical.remove(key);
    }
    for button in &out.drop_buttons {
        mouse.0.reset(*button);
    }
    if out.hold_motion {
        mouse.1.delta = Vec2::ZERO;
    }
    let mut typed = out.passed.clone();
    for act in &out.act {
        match *act {
            Act::Key { key, still_down } => {
                keys.press(key);
                typed.push(key);
                if still_down {
                    pad.physical.insert(key);
                } else {
                    pad.pulse.push(key);
                }
            }
            Act::Button { button, still_down } => {
                mouse.0.press(button);
                if !still_down {
                    pad.mouse_pulse.push(button);
                }
            }
        }
    }
    if !out.trail.is_empty() {
        write_trail(&mut pad.trail, &mut pad.trail_lines, &p.path, &out.trail);
    }

    // Release inputs that are no longer down (or whose controller disconnected). A key stays down
    // while another held source or the physical keyboard still holds it.
    let gone: Vec<(Entity, Source)> = pad.held.keys().filter(|k| !down.contains(*k)).copied().collect();
    for k in gone {
        let released = pad.held.remove(&k).unwrap_or_default();
        for key in released {
            if !pad.held.values().any(|v| v.contains(&key)) && !pad.physical.contains(&key) {
                keys.release(key);
            }
        }
    }
    // Keys still held by the pad that Bevy dropped (physical key-up of the same key, focus loss):
    // put them back without a new just-pressed edge.
    let restore: HashSet<KeyCode> = pad.held.values().flatten().copied().filter(|k| !keys.pressed(*k)).collect();
    for key in restore {
        keys.press(key);
        keys.clear_just_pressed(key);
        keys.clear_just_released(key);
    }
    // View outside battle: tap hides/shows the text box (F1), hold switches fullscreen (F12).
    let view = Source::Button(GamepadButton::Select);
    let view_held = down.iter().any(|(_, s)| *s == view);
    let view_pressed_now = down.iter().any(|k| k.1 == view && !pad.held.contains_key(k));
    let in_battle = matches!(ctx, Ctx::Battle { .. } | Ctx::BattleTeam);
    if let Some(key) = view_gesture(&mut pad.view_since, &mut pad.view_fired, view_pressed_now, view_held, in_battle, time.elapsed_secs()) {
        keys.press(key);
        pad.pulse.push(key);
    }
    // L3 held for half a second changes the game speed while walking (D-24).
    let l3 = Source::Button(GamepadButton::LeftThumb);
    let l3_held = ctx == Ctx::Field && down.iter().any(|(_, s)| *s == l3);
    if speed_hold(&mut pad.speed_since, &mut pad.speed_fired, l3_held, time.elapsed_secs()) {
        keys.press(KeyCode::KeyZ);
        pad.pulse.push(KeyCode::KeyZ);
    }
    // Settings on the keyboard: arrows move the same cursor as the D-pad, Enter toggles its row
    // (each row's own key still works too). Held arrows repeat, like a text cursor.
    if ctx == Ctx::Menu {
        for key in typed {
            let d = match key {
                KeyCode::ArrowUp => Some(Dir::Up),
                KeyCode::ArrowDown => Some(Dir::Down),
                KeyCode::ArrowLeft => Some(Dir::Left),
                KeyCode::ArrowRight => Some(Dir::Right),
                _ => None,
            };
            if let Some(d) = d {
                pad.row = menu_move(pad.row, MENU_ROWS.len(), d);
            } else if matches!(key, KeyCode::Enter | KeyCode::NumpadEnter) {
                let row_key = MENU_ROWS[pad.row % MENU_ROWS.len()].0;
                keys.press(row_key);
                pad.pulse.push(row_key);
            }
        }
    }
    // Press inputs that just went down, mapped for the screen that is showing now.
    let mut fresh: Vec<(Entity, Source)> = down.into_iter().filter(|k| !pad.held.contains_key(k)).collect();
    fresh.sort_by_key(|(e, s)| (e.to_bits(), format!("{s:?}")));
    let mut pad_style = None;
    for k in fresh {
        if let Ok((_, gamepad)) = pads.get(k.0) {
            pad_style = Some(style_of(gamepad));
        }
        let mapped = keys_for(ctx, k.1, p.battle_slice, &mut pad.row);
        for key in &mapped {
            keys.press(*key);
        }
        pad.held.insert(k, mapped);
    }

    // Prompt mode follows the device in use (input_gate); button names follow the controller last used.
    if let Some(style) = pad_style.or(look_style) {
        pad.style = style;
    }
    pad.active = pad.gate.pad_prompts;
}

/// The input trail file next to the config file: `config.ini` -> `input-trail.txt` (a test run's
/// `pad-smoke-config.ini` -> `pad-smoke-input-trail.txt`).
pub(super) fn trail_path(config: &std::path::Path) -> std::path::PathBuf {
    let name = config.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    config.with_file_name(if name.ends_with("config.ini") { name.replace("config.ini", "input-trail.txt") } else { "input-trail.txt".into() })
}

/// The trail is capped: past this size it is moved to `<name>.old` (replacing the older one) at the
/// start of a session, and a session writes at most TRAIL_SESSION_LINES lines (one long session with a
/// mirror would otherwise grow it without limit).
const TRAIL_CAP: u64 = 256 * 1024;
const TRAIL_SESSION_LINES: usize = 2000;

/// How many of `new` lines a session that already wrote `written` may still write, and whether the
/// closing "stopped" line is due now.
fn trail_budget(written: usize, new: usize) -> (usize, bool) {
    let left = TRAIL_SESSION_LINES.saturating_sub(written);
    (new.min(left), written < TRAIL_SESSION_LINES && new >= left)
}

/// Appends input_gate's lines (D-47 rule 5) with the time of day (UTC). Opens the file on the first
/// line of a session, with a header line. Failing to write never affects the game.
fn write_trail(file: &mut Option<std::fs::File>, written: &mut usize, config: &std::path::Path, lines: &[String]) {
    let (take, stop) = trail_budget(*written, lines.len());
    if take == 0 && !stop {
        return;
    }
    use std::io::Write;
    if file.is_none() {
        let path = trail_path(config);
        if std::fs::metadata(&path).is_ok_and(|m| m.len() > TRAIL_CAP) {
            let _ = std::fs::rename(&path, path.with_extension("txt.old"));
        }
        *file = std::fs::OpenOptions::new().create(true).append(true).open(&path).ok();
        if let Some(f) = file.as_mut() {
            let _ = writeln!(f, "-- session {} UTC (times are seconds since the game started)", utc_now());
        }
    }
    if let Some(f) = file.as_mut() {
        let clock = utc_now();
        let clock = clock.split(' ').nth(1).unwrap_or("");
        for line in &lines[..take] {
            let _ = writeln!(f, "{clock} {line}");
        }
        if stop {
            let _ = writeln!(f, "{clock} trail stopped: {TRAIL_SESSION_LINES} lines this session, the rest of the session is not written");
        }
    }
    *written += take;
}

/// "YYYY-MM-DD HH:MM:SS.mmm" in UTC, from the system clock.
fn utc_now() -> String {
    let d = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default();
    let (secs, millis) = (d.as_secs(), d.subsec_millis());
    let days = (secs / 86_400) as i64;
    let rem = secs % 86_400;
    // Days since 1970-01-01 to a civil date (Howard Hinnant's algorithm).
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    format!("{year:04}-{month:02}-{day:02} {:02}:{:02}:{:02}.{millis:03}", rem / 3600, rem % 3600 / 60, rem % 60)
}

fn style_of(gamepad: &Gamepad) -> Style {
    // Sony's USB vendor id; everything else gets Xbox names (XInput / Windows.Gaming.Input pads).
    if gamepad.vendor_id() == Some(0x054C) { Style::PlayStation } else { Style::Xbox }
}

// ------------------------------- on-screen prompts in controller mode -------------------------------

pub(super) fn field_controls(pad: &Pad, battle_slice: bool) -> String {
    use GamepadButton as B;
    let mut s = format!(
        // Same items as the keyboard line (it lists no orbit keys either), so it stays on one line.
        "L-stick: Move   Hold {}: Run   {}: Interact   R-stick: Look   {}: Speed   {}: Menu   {}: Team",
        pad.name(B::East),
        pad.name(B::South),
        pad.name(B::LeftThumb),
        pad.name(B::Start),
        pad.name(B::West)
    );
    if battle_slice {
        s.push_str(&format!("   {}: Rival battle", pad.name(B::North)));
    }
    s
}

pub(super) fn starter_choices(pad: &Pad) -> String {
    use GamepadButton as B;
    format!(
        "Choose your partner:   {}  Bulbasaur     {}  Charmander     {}  Squirtle",
        pad.name(B::West),
        pad.name(B::North),
        pad.name(B::East)
    )
}

pub(super) fn continue_hint(pad: &Pad) -> String {
    format!("{}: Continue", pad.name(GamepadButton::South))
}

/// Yes/No prompts are baked into the dialogue text as "1: Yes    2: No".
pub(super) fn choice_text(pad: &Pad, text: &str) -> String {
    text.replace(
        "1: Yes    2: No",
        &format!("{}: Yes    {}: No", pad.name(GamepadButton::South), pad.name(GamepadButton::East)),
    )
}

/// The settings menu: every row in two columns with a cursor. On the keyboard each row also
/// shows its own key; with a controller the footer names the controller's buttons.
pub(super) fn settings_text(pad: &Pad, on: impl Fn(KeyCode) -> bool, reset_pending: bool, keyboard: bool) -> String {
    use GamepadButton as B;
    let cell = |i: usize| {
        let (key, label) = MENU_ROWS[i];
        let mark = if pad.row % MENU_ROWS.len() == i { ">" } else { " " };
        let state = if ACTION_ROWS.contains(&key) { String::new() } else if on(key) { ": ON".into() } else { ": OFF".into() };
        if keyboard { format!("{mark} {}  {label}{state}", key_label(key)) } else { format!("{mark} {label}{state}") }
    };
    // Left column takes the extra row when the count is odd, so every row is listed.
    let half = MENU_ROWS.len().div_ceil(2);
    let width = (0..half).map(|i| cell(i).chars().count()).max().unwrap_or(0) + 4;
    let mut s = String::from("SETTINGS\n\n");
    for i in 0..half {
        let right = if i + half < MENU_ROWS.len() { cell(i + half) } else { String::new() };
        s.push_str(format!("{:<width$}{right}", cell(i)).trim_end());
        s.push('\n');
    }
    if keyboard {
        s.push_str(
            "\nArrows: Select   Enter: Toggle   Tab / Esc: Close     Changes save automatically.\n\
             F1: Hide or show the text box while exploring     F12, F11 or Alt+Enter: Fullscreen",
        );
        s.push_str(if reset_pending {
            "\nStart a new game? Press R again to confirm. Your current save is kept as a backup."
        } else {
            "\nR: Start a new game   F5: save while exploring"
        });
        return s;
    }
    s.push_str(&format!(
        "\nD-pad: Select   {}: Toggle   {} / {}: Close     Changes save automatically.\n{}: Hide or show the text box while exploring     Hold {}: Fullscreen",
        pad.name(B::South),
        pad.name(B::East),
        pad.name(B::Start),
        pad.name(B::Select),
        pad.name(B::Select)
    ));
    s.push_str(if reset_pending {
        "\nReset all saved progress? Press R on the keyboard again to confirm. Your previous save is backed up."
    } else {
        "\nKeyboard R: Reset saved progress (keeps where you are)"
    });
    s
}

// ---------------------------------------------------------------------------------------------
// `--pad-smoke`: drive a synthetic controller through Bevy's own gamepad pipeline (the same
// connection / raw button / raw axis messages gilrs emits for a real pad), plus synthetic
// physical-keyboard messages, and check every mapping, the keyboard/pad key ownership and the
// on-screen prompt switching. Writes pad-smoke-result.json next to the exe and exits 1 on any
// failed or missing check. Saves and config.ini are not touched (QA mode + scratch config path),
// and main() forces the settings it needs, so no check can be skipped.
// ---------------------------------------------------------------------------------------------
use bevy::input::gamepad::{GamepadAxis, GamepadConnection, GamepadConnectionEvent, RawGamepadAxisChangedEvent, RawGamepadButtonChangedEvent, RawGamepadEvent};
use bevy::input::keyboard::Key;
use bevy::render::view::screenshot::{Screenshot, save_to_disk};

/// Every check the smoke must record; fewer means something was skipped, which fails the run.
const EXPECTED_CHECKS: usize = 45;

#[derive(Resource)]
pub(super) struct PadSmoke {
    pub enabled: bool,
    report: std::path::PathBuf,
    frame: u32,
    step: usize,
    wait: u32,
    pad: Option<Entity>,
    mark: String,
    mark_f: f32,
    mark_n: usize,
    /// The walk with copied arrows (D-47): direction changes so far, frames showing keyboard prompts,
    /// the first such frame's text, and a copy waiting to be sent after its stick change.
    walk: usize,
    bad: usize,
    first_bad: String,
    late_copy: Option<(KeyCode, f32)>,
    checks: Vec<serde_json::Value>,
}

impl PadSmoke {
    pub fn new(enabled: bool, report: std::path::PathBuf) -> Self {
        Self { enabled, report, frame: 0, step: 0, wait: 0, pad: None, mark: String::new(), mark_f: 0., mark_n: 0, walk: 0, bad: 0, first_bad: String::new(), late_copy: None, checks: vec![] }
    }
    fn check(&mut self, name: &str, ok: bool, detail: String) {
        eprintln!("[pad-smoke] {} {name}: {detail}", if ok { "PASS" } else { "FAIL" });
        self.checks.push(serde_json::json!({ "check": name, "passed": ok, "detail": detail }));
    }
}

fn key_event(key: KeyCode, pressed: bool) -> KeyboardInput {
    KeyboardInput {
        key_code: key,
        logical_key: Key::Unidentified(bevy::input::keyboard::NativeKey::Unidentified),
        state: if pressed { ButtonState::Pressed } else { ButtonState::Released },
        text: None,
        repeat: false,
        window: Entity::PLACEHOLDER,
    }
}

/// A held key's repeat (the operating system resends it while it stays down).
fn key_repeat(key: KeyCode) -> KeyboardInput {
    KeyboardInput { repeat: true, ..key_event(key, true) }
}

type Writers<'w> = (
    MessageWriter<'w, GamepadConnectionEvent>,
    MessageWriter<'w, RawGamepadButtonChangedEvent>,
    MessageWriter<'w, RawGamepadAxisChangedEvent>,
    MessageWriter<'w, RawGamepadEvent>,
    MessageWriter<'w, KeyboardInput>,
    MessageWriter<'w, KeyboardFocusLost>,
    MessageWriter<'w, AppExit>,
);

pub(super) fn pad_smoke(
    mut t: ResMut<PadSmoke>,
    pad: Res<Pad>,
    pads: Query<(), With<Gamepad>>,
    keys: Res<ButtonInput<KeyCode>>,
    state: (Res<Preferences>, Res<Simulation>, Res<battle_screen::Screen>, Res<persistence::Session>, Res<super::start_menu::StartMenu>),
    texts: (
        Query<&Text, With<super::Hud>>,
        Query<&Text, With<battle_screen::ButtonLabel>>,
        Query<&ChildOf, With<super::Hud>>,
        Query<&Visibility>,
    ),
    mut commands: Commands,
    mut w: Writers,
    time: Res<Time>,
) {
    use GamepadButton as B;
    // Plain &mut so t.check(..., t.mark) gets a two-phase borrow (ResMut's DerefMut does not).
    let t = &mut *t;
    if !t.enabled {
        return;
    }
    t.frame += 1;
    if t.frame < 90 {
        return;
    }
    if t.wait > 0 {
        t.wait -= 1;
        return;
    }
    let (p, s, battle, session, menu) = state;
    let hud = texts.0.iter().next().map(|x| x.0.clone()).unwrap_or_default();
    let labels: Vec<String> = texts.1.iter().map(|x| x.0.clone()).collect();
    // The field text box is the Hud text's parent node.
    let box_shown = texts.2.iter().next().and_then(|c| texts.3.get(c.parent()).ok()).is_some_and(|v| *v != Visibility::Hidden);
    let pos = |s: &Simulation| format!("{:?} {:?} {:?}", s.game.map, s.game.position, s.free.position);
    let id = t.pad;
    let e = id.unwrap_or(Entity::PLACEHOLDER);
    // Same messages bevy_gilrs sends for a real pad: the wrapped RawGamepadEvent plus the specific one.
    let mut out: Vec<RawGamepadEvent> = Vec::new();
    let mut kb: Vec<KeyboardInput> = Vec::new();
    let mut lose_focus = false;
    let b = |button: GamepadButton, v: f32| RawGamepadEvent::from(RawGamepadButtonChangedEvent::new(e, button, v));
    let a = |ax: GamepadAxis, v: f32| RawGamepadEvent::from(RawGamepadAxisChangedEvent::new(e, ax, v));
    let up = KeyCode::ArrowUp;
    let step = t.step;
    t.step += 1;
    match step {
        0 if time.elapsed_secs() < input_gate::LAUNCH_SECS + 0.5 => {
            // Connect after the launch window: a pad connected at launch starts on controller prompts.
            t.step = step;
        }
        0 => {
            let e = commands.spawn_empty().id();
            t.pad = Some(e);
            out.push(RawGamepadEvent::Connection(GamepadConnectionEvent::new(e, GamepadConnection::Connected {
                name: "pad-smoke virtual controller".into(),
                vendor_id: None,
                product_id: None,
            })));
            t.wait = 10;
        }
        1 => {
            let live = id.is_some_and(|e| pads.get(e).is_ok());
            t.check("controller connects", live && pad.connected, format!("virtual pad has Gamepad: {live}, Pad.connected = {}", pad.connected));
            t.check("prompts name keyboard keys before the pad is used", hud.contains("1  Bulbasaur") && !pad.active, format!("pad.active = {}; HUD: {}", pad.active, hud.lines().nth(1).unwrap_or("")));
            out.push(b(B::West, 1.0));
            t.wait = 4;
        }
        2 => {
            out.push(b(B::West, 0.0));
            t.wait = 10;
        }
        3 => {
            let party = session.state.party.len();
            t.check("X picks the first starter", party > 0, format!("party size {party} after X"));
            t.check("prompts switch to controller buttons", pad.active && hud.contains("A: Interact") && !hud.contains("Space: Interact"), format!("pad.active = {}; HUD: {}", pad.active, hud.lines().nth(1).unwrap_or("")));
            commands.spawn(Screenshot::primary_window()).observe(save_to_disk(t.report.with_file_name("pad-smoke-field.png")));
            t.mark = pos(&s);
            out.push(b(B::DPadUp, 1.0));
            t.wait = 30;
        }
        4 => {
            let now = pos(&s);
            t.check("D-pad walks", now != t.mark, format!("before [{}] after [{now}]", t.mark));
            // Physical Up pressed and released while the pad still holds Up.
            kb.push(key_event(up, true));
            t.wait = 3;
        }
        5 => {
            kb.push(key_event(up, false));
            kb.push(key_event(KeyCode::PageUp, true));
            t.wait = 3;
        }
        6 => {
            t.check("keyboard key-up does not drop a pad-held key", keys.pressed(up), format!("ArrowUp pressed = {}", keys.pressed(up)));
            // While the controller is in use, a key does nothing (D-47 rule 2; mixing both devices at
            // the same moment is given up, since a real key cannot be told from a copied one).
            let page_up = keys.pressed(KeyCode::PageUp);
            t.check("a key pressed while the controller is in use does nothing", !page_up, format!("PageUp pressed = {page_up}"));
            kb.push(key_event(KeyCode::PageUp, false));
            // Nor does it switch the prompts (D-47).
            t.check("a key the controller is also pressing keeps controller prompts", pad.active && hud.contains("A: Interact"), format!("pad.active = {}; HUD: {}", pad.active, hud.lines().nth(1).unwrap_or("")));
            lose_focus = true;
            t.wait = 3;
        }
        7 => {
            t.check("focus loss does not drop a pad-held key", keys.pressed(up), format!("ArrowUp pressed = {}", keys.pressed(up)));
            out.push(b(B::DPadUp, 0.0));
            t.mark_f = time.elapsed_secs();
            t.wait = 5;
        }
        8 => {
            // The keyboard takes over once the controller has rested (D-47): wait for that.
            if time.elapsed_secs() - t.mark_f < 0.4 {
                t.step = step;
                t.wait = 2;
            } else {
                t.check("pad release frees its key", !keys.pressed(up), format!("ArrowUp pressed = {}", keys.pressed(up)));
                // Reverse overlap: physical Up held while the pad presses and releases Up. On controller
                // prompts it is held back for a moment first.
                kb.push(key_event(up, true));
                t.mark_f = time.elapsed_secs();
            }
        }
        9 if time.elapsed_secs() - t.mark_f < 0.15 => {
            t.step = step;
        }
        9 => {
            t.check("keyboard use switches prompts back to keys", !pad.active && hud.contains("Space: Interact"), format!("pad.active = {}; HUD: {}", pad.active, hud.lines().nth(1).unwrap_or("")));
            out.push(b(B::DPadUp, 1.0));
            t.wait = 3;
        }
        10 => {
            out.push(b(B::DPadUp, 0.0));
            t.wait = 3;
        }
        11 => {
            t.check("pad release does not drop a keyboard-held key", keys.pressed(up), format!("ArrowUp pressed = {}", keys.pressed(up)));
            kb.push(key_event(up, false));
            t.wait = 3;
        }
        12 => {
            t.check("keyboard release frees it", !keys.pressed(up), format!("ArrowUp pressed = {}", keys.pressed(up)));
            t.mark = pos(&s);
            out.push(a(GamepadAxis::LeftStickY, 1.0));
            t.wait = 45;
        }
        13 => {
            out.push(a(GamepadAxis::LeftStickY, 0.0));
            t.wait = 30;
        }
        14 => {
            let now = pos(&s);
            let stuck = keys.pressed(up);
            t.check("left stick walks", now != t.mark && !stuck, format!("before [{}] after [{now}]; ArrowUp still held: {stuck}", t.mark));
            t.mark_f = p.angle;
            out.push(a(GamepadAxis::RightStickX, 1.0));
            t.wait = 30;
        }
        15 => {
            out.push(a(GamepadAxis::RightStickX, 0.0));
            t.check("right stick turns the camera", p.third_person && p.orbit && p.angle < t.mark_f - 0.2, format!("angle {:.3} -> {:.3}", t.mark_f, p.angle));
            t.wait = 5;
        }
        16 => {
            out.push(b(B::Start, 1.0));
            t.wait = 3;
        }
        17 => {
            out.push(b(B::Start, 0.0));
            // BL-2977: Menu opens the start menu; the settings are its OPTION entry (POKéMON, BAG, SAVE, OPTION).
            t.check("Menu button opens the start menu", menu.open, format!("start menu open = {}", menu.open));
            commands.spawn(Screenshot::primary_window()).observe(save_to_disk(t.report.with_file_name("pad-smoke-start-menu.png")));
            out.push(b(B::DPadDown, 1.0));
            t.wait = 20;
        }
        // Down until SAVE, past whatever entries come before it (BAG, RED).
        18 if t.mark != "down-released" && menu.current(!session.state.party.is_empty(), session.state.events.flag_get(super::pokedex_screen::POKEDEX_FLAG)) != Some(super::start_menu::Entry::Save) => {
            out.push(b(B::DPadDown, 0.0));
            t.mark = "down-released".into();
            t.step = step;
            t.wait = 3;
        }
        18 if t.mark == "down-released" => {
            out.push(b(B::DPadDown, 1.0));
            t.mark = "down-pressed".into();
            t.step = step;
            t.wait = 20;
        }
        // On SAVE (BL-2977): A asks the question; Menu there goes back to the menu and saves nothing.
        18 => {
            t.mark.clear();
            out.push(b(B::DPadDown, 0.0));
            out.push(b(B::South, 1.0));
            t.wait = 3;
        }
        19 if t.mark != "save-asked" => {
            out.push(b(B::South, 0.0));
            t.check("A on SAVE asks the question", menu.asking == Some(true), format!("asking {:?}", menu.asking));
            out.push(b(B::Start, 1.0));
            t.mark = "save-asked".into();
            t.step = step;
            t.wait = 3;
        }
        19 => {
            out.push(b(B::Start, 0.0));
            let notice = session.notice.as_ref().map(|n| n.0.clone());
            t.check(
                "Menu on SAVE's question goes back and saves nothing",
                menu.open && menu.asking.is_none() && notice.is_none(),
                format!("start menu {}, asking {:?}, notice {notice:?}", menu.open, menu.asking),
            );
            t.mark.clear();
            out.push(b(B::DPadDown, 1.0));
            t.wait = 3;
        }
        20 => {
            out.push(b(B::DPadDown, 0.0));
            out.push(b(B::South, 1.0));
            t.wait = 3;
        }
        21 => {
            out.push(b(B::South, 0.0));
            t.check("A on OPTION opens settings", p.menu && !menu.open, format!("settings {} start menu {}", p.menu, menu.open));
            out.push(b(B::DPadDown, 1.0));
            t.wait = 3;
        }
        22 => {
            out.push(b(B::DPadDown, 0.0));
            t.wait = 3;
        }
        23 => {
            out.push(b(B::DPadDown, 1.0));
            t.wait = 3;
        }
        24 => {
            out.push(b(B::DPadDown, 0.0));
            t.check("D-pad moves the settings cursor", pad.row == 2, format!("row = {} ({})", pad.row, MENU_ROWS[pad.row].1));
            t.check("settings show the cursor and controller buttons", hud.contains("> Third-person camera") && hud.contains("A: Toggle") && !hud.contains("Tab / Esc: Close"), format!("cursor line present: {}", hud.contains("> Third-person camera")));
            commands.spawn(Screenshot::primary_window()).observe(save_to_disk(t.report.with_file_name("pad-smoke-settings.png")));
            t.mark = p.third_person.to_string();
            out.push(b(B::South, 1.0));
            t.wait = 3;
        }
        25 => {
            out.push(b(B::South, 0.0));
            let now = p.third_person.to_string();
            t.check("A toggles the selected setting", now != t.mark, format!("third_person {} -> {now}", t.mark));
            t.wait = 3;
        }
        26 => {
            out.push(b(B::South, 1.0));
            t.wait = 3;
        }
        27 => {
            out.push(b(B::South, 0.0));
            let now = p.third_person.to_string();
            t.check("A toggles it back", now == t.mark, format!("third_person restored to {now}"));
            out.push(b(B::East, 1.0));
            t.wait = 3;
        }
        28 => {
            out.push(b(B::East, 0.0));
            t.check("B closes settings", !p.menu, format!("menu = {}", p.menu));
            t.wait = 10;
        }
        29 => {
            // As in FireRed, closing OPTION returns to the start menu; B closes it.
            t.check("closing settings returns to the start menu", menu.open, format!("start menu open = {}", menu.open));
            out.push(b(B::East, 1.0));
            t.wait = 3;
        }
        30 => {
            out.push(b(B::East, 0.0));
            t.wait = 3;
        }
        31 if !t.mark.starts_with("closed:") => {
            t.check("B closes the start menu", !menu.open, format!("start menu open = {}", menu.open));
            t.mark = "closed:".into();
            t.step = step;
            t.wait = 7;
        }
        31 => {
            t.mark_n = battle.battle.turn as usize;
            out.push(b(B::North, 1.0));
            // Keep Y held across the screen change: it must stay the battle key, not become move 4.
            t.wait = 20;
        }
        32 if t.mark == "26: resting" => {
            // A keyboard key the battle ignores, once the controller has rested (D-47): prompts must
            // switch back to keys mid-battle.
            if time.elapsed_secs() - t.mark_f < 0.4 {
                t.step = step;
            } else {
                kb.push(key_event(KeyCode::ShiftLeft, true));
                t.mark.clear();
                t.wait = 5;
            }
        }
        32 => {
            let turn = battle.battle.turn as usize;
            t.check("Y opens the rival battle", battle.active, format!("battle.active = {}", battle.active));
            t.check("held button does not leak into the battle", turn == t.mark_n, format!("turn {} -> {turn} while Y stayed held", t.mark_n));
            let ok = labels.iter().any(|l| l.starts_with("A  ")) && labels.iter().any(|l| l == "View  Return") && !labels.iter().any(|l| l == "Esc Return");
            t.check("battle buttons name controller buttons", ok, format!("labels: {labels:?}"));
            commands.spawn(Screenshot::primary_window()).observe(save_to_disk(t.report.with_file_name("pad-smoke-battle.png")));
            out.push(b(B::North, 0.0));
            t.mark = "26: resting".into();
            t.mark_f = time.elapsed_secs();
            t.step = step;
        }
        33 => {
            kb.push(key_event(KeyCode::ShiftLeft, false));
            // The first key after controller use acts after a short hold-back (D-47).
            t.wait = 30;
        }
        34 => {
            let ok = labels.iter().any(|l| l == "Esc Return") && labels.iter().any(|l| l.starts_with("1  ")) && !labels.iter().any(|l| l == "View  Return");
            t.check("battle prompts follow a switch to the keyboard", ok, format!("labels: {labels:?}"));
            // A keyboard move: the battle redraws in keyboard mode whether or not the prompt-mode
            // trigger works, so the pad-return check below depends only on that trigger.
            t.mark_n = battle.battle.turn as usize * 10_000 + battle.battle.log.len();
            kb.push(key_event(KeyCode::Digit1, true));
            t.wait = 3;
        }
        35 => {
            kb.push(key_event(KeyCode::Digit1, false));
            t.wait = 60;
        }
        36 => {
            let now = battle.battle.turn as usize * 10_000 + battle.battle.log.len();
            t.check("keyboard 1 still uses move 1 with a pad connected", now > t.mark_n, format!("turn*10000+log {} -> {now}", t.mark_n));
            // D-pad does nothing in battle (asserted below), so only the prompt-mode switch can redraw.
            t.mark_n = now;
            out.push(b(B::DPadUp, 1.0));
            t.wait = 3;
        }
        37 => {
            out.push(b(B::DPadUp, 0.0));
            t.wait = 5;
        }
        38 => {
            let now = battle.battle.turn as usize * 10_000 + battle.battle.log.len();
            t.check("D-pad leaves the battle unchanged", now == t.mark_n && battle.active, format!("turn*10000+log {} -> {now}, active {}", t.mark_n, battle.active));
            let ok = labels.iter().any(|l| l == "View  Return") && labels.iter().any(|l| l.starts_with("A  "));
            t.check("battle prompts follow a switch back to the pad", ok, format!("labels: {labels:?}"));
            t.mark_n = battle.battle.turn as usize * 10_000 + battle.battle.log.len();
            out.push(b(B::South, 1.0));
            t.wait = 3;
        }
        39 => {
            out.push(b(B::South, 0.0));
            t.wait = 60;
        }
        40 => {
            let now = battle.battle.turn as usize * 10_000 + battle.battle.log.len();
            t.check("A uses move 1 in battle", now > t.mark_n, format!("turn*10000+log {} -> {now}", t.mark_n));
            out.push(b(B::Select, 1.0));
            t.wait = 3;
        }
        41 => {
            out.push(b(B::Select, 0.0));
            t.wait = 10;
        }
        42 => {
            t.check("View returns from the rival battle", !battle.active, format!("battle.active = {}", battle.active));
            t.wait = 10;
        }
        43 => {
            // Exploring again: View is F1, which hides the text box.
            out.push(b(B::Select, 1.0));
            t.wait = 3;
        }
        44 => {
            out.push(b(B::Select, 0.0));
            t.wait = 5;
        }
        45 => {
            t.check("View hides the text box while exploring", p.hud_hidden && !box_shown, format!("hud_hidden = {}, box shown = {box_shown}", p.hud_hidden));
            out.push(b(B::Select, 1.0));
            t.wait = 3;
        }
        46 => {
            out.push(b(B::Select, 0.0));
            t.wait = 5;
        }
        47 => {
            t.check("View shows the text box again", !p.hud_hidden && box_shown, format!("hud_hidden = {}, box shown = {box_shown}", p.hud_hidden));
            // Hold View: fullscreen switches (the hidden smoke window itself never changes mode).
            t.mark = p.fullscreen.to_string();
            t.mark_f = time.elapsed_secs();
            out.push(b(B::Select, 1.0));
            t.wait = 5;
        }
        48 | 50 => {
            let now = p.fullscreen.to_string();
            let held_for = time.elapsed_secs() - t.mark_f;
            if now == t.mark && held_for < 5.0 {
                t.step = step; // keep holding: the hold time is seconds, not frames
                t.wait = 5;
            } else {
                let name = if step == 48 { "holding View switches fullscreen, not the text box" } else { "holding View again switches it back" };
                t.check(name, now != t.mark && box_shown && !p.hud_hidden, format!("fullscreen {} -> {now} after {held_for:.2}s; box shown = {box_shown}", t.mark));
                out.push(b(B::Select, 0.0));
                t.wait = 10;
            }
        }
        49 => {
            t.mark = p.fullscreen.to_string();
            t.mark_f = time.elapsed_secs();
            out.push(b(B::Select, 1.0));
            t.wait = 5;
        }
        51 => {
            // A copy before the controller reading (D-47): the controller rests, an Up key arrives, and
            // 20 ms later the stick goes up. Then a walk with direction changes, copied arrows arriving
            // just before or after each change and repeating: the prompts must stay on the controller on
            // every frame.
            t.mark_f = time.elapsed_secs();
            t.walk = 0;
            t.bad = 0;
            t.first_bad.clear();
            t.late_copy = None;
        }
        52 if time.elapsed_secs() - t.mark_f < 0.4 => {
            t.step = step;
        }
        52 => {
            kb.push(key_event(up, true));
            t.mark_f = time.elapsed_secs();
        }
        53 if time.elapsed_secs() - t.mark_f < 0.02 => {
            t.step = step;
        }
        53 => {
            out.push(a(GamepadAxis::LeftStickY, 1.0));
            t.mark_f = time.elapsed_secs();
        }
        54 => {
            if !(pad.shows_pad() && hud.contains("A: Interact")) {
                t.bad += 1;
                if t.first_bad.is_empty() {
                    t.first_bad = hud.lines().nth(1).unwrap_or("").to_string();
                }
            }
            let now = time.elapsed_secs();
            // (stick x, stick y, the arrow a copier sends for it): up, a light up-right (0.2, under our
            // walking threshold), right, down, left.
            const DIRS: [(f32, f32, KeyCode); 5] = [
                (0., 1., KeyCode::ArrowUp),
                (0.15, 0.15, KeyCode::ArrowRight),
                (1., 0., KeyCode::ArrowRight),
                (0., -1., KeyCode::ArrowDown),
                (-1., 0., KeyCode::ArrowLeft),
            ];
            if let Some((key, when)) = t.late_copy {
                if now >= when {
                    kb.push(key_event(key, true));
                    t.late_copy = None;
                }
            }
            let next = 1 + t.walk;
            if now - t.mark_f >= 0.25 * next as f32 && next < DIRS.len() {
                let (x, y, key) = DIRS[next];
                let old = DIRS[t.walk].2;
                kb.push(key_event(old, false));
                if next % 2 == 0 {
                    // The copy first, the stick a frame later.
                    kb.push(key_event(key, true));
                } else {
                    // The stick first, the copy 30 ms later.
                    t.late_copy = Some((key, now + 0.03));
                }
                out.push(a(GamepadAxis::LeftStickX, x));
                out.push(a(GamepadAxis::LeftStickY, y));
                t.walk = next;
            } else if t.frame % 8 == 0 {
                kb.push(key_repeat(DIRS[t.walk].2));
            }
            if now - t.mark_f < 0.25 * DIRS.len() as f32 {
                t.step = step;
            } else {
                t.check("prompts stay on the controller on every frame of a walk with copied arrows (D-47)", t.bad == 0, format!("{} frames showed keyboard prompts; first: {}", t.bad, t.first_bad));
                out.push(a(GamepadAxis::LeftStickX, 0.0));
                out.push(a(GamepadAxis::LeftStickY, 0.0));
                kb.push(key_event(DIRS[t.walk].2, false));
                kb.push(key_event(up, false));
                t.wait = 5;
            }
        }
        55 => {
            // A key arriving as a button goes down is dropped: it does not act.
            out.push(b(B::South, 1.0));
            kb.push(key_event(KeyCode::Enter, true));
            t.wait = 2;
        }
        56 => {
            let enter = keys.pressed(KeyCode::Enter);
            t.check("a key arriving with a controller press does not act (D-47)", !enter && pad.shows_pad(), format!("Enter pressed = {enter}, shows_pad = {}", pad.shows_pad()));
            out.push(b(B::South, 0.0));
            kb.push(key_event(KeyCode::Enter, false));
            t.wait = 10;
        }
        57 => {
            // D-47 rule 5: the trail has a line for the copies dropped above.
            let trail = std::fs::read_to_string(trail_path(&p.path)).unwrap_or_default();
            let dropped = trail.lines().filter(|l| l.contains("dropped")).count();
            let enter = trail.lines().any(|l| l.contains("dropped key Enter"));
            t.check("the input trail records the dropped copies (D-47)", dropped >= 3 && enter, format!("{dropped} dropped lines, Enter among them: {enter}"));
        }
        58 => {
            out.push(RawGamepadEvent::Connection(GamepadConnectionEvent::new(e, GamepadConnection::Disconnected)));
            t.wait = 10;
        }
        _ => {
            let stuck: Vec<String> = keys.get_pressed().map(|k| format!("{k:?}")).collect();
            let gone = t.pad.is_some_and(|e| pads.get(e).is_err());
            t.check("disconnect releases everything", gone && stuck.is_empty(), format!("virtual pad removed: {gone}, other pads connected: {}, keys still down: {stuck:?}", pad.connected));
            t.check("disconnect switches prompts back to keys", !pad.shows_pad() && hud.contains("Space: Interact"), format!("shows_pad = {}", pad.shows_pad()));
            let n = t.checks.len();
            t.check("every expected check ran", n == EXPECTED_CHECKS - 1, format!("{n} checks before this one, expected {}", EXPECTED_CHECKS - 1));
            let passed = t.checks.iter().all(|c| c["passed"] == true);
            let report = serde_json::json!({ "passed": passed, "frames": t.frame, "checks": t.checks });
            let _ = crate::smoke_report::write(&t.report, serde_json::to_string_pretty(&report).unwrap());
            w.6.write(if passed { AppExit::Success } else { AppExit::error() });
            t.enabled = false;
            if !passed {
                // main() drops App::run()'s exit code, so fail the process explicitly for build.ps1.
                std::process::exit(1);
            }
        }
    }
    for ev in out {
        match &ev {
            RawGamepadEvent::Connection(c) => {
                w.0.write(c.clone());
            }
            RawGamepadEvent::Button(x) => {
                w.1.write(x.clone());
            }
            RawGamepadEvent::Axis(x) => {
                w.2.write(x.clone());
            }
        }
        w.3.write(ev);
    }
    for ev in kb {
        w.4.write(ev);
    }
    if lose_focus {
        w.5.write(KeyboardFocusLost);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use GamepadButton as B;

    fn map(ctx: Ctx, b: GamepadButton) -> Vec<KeyCode> {
        keys_for(ctx, Source::Button(b), true, &mut 0)
    }

    #[test]
    fn a_session_writes_a_bounded_trail() {
        assert_eq!(trail_budget(0, 3), (3, false));
        assert_eq!(trail_budget(TRAIL_SESSION_LINES - 2, 5), (2, true));
        assert_eq!(trail_budget(TRAIL_SESSION_LINES - 2, 2), (2, true));
        assert_eq!(trail_budget(TRAIL_SESSION_LINES, 4), (0, false));
    }

    #[test]
    fn every_screen_maps_the_documented_buttons() {
        use KeyCode as K;
        assert_eq!(map(Ctx::Field, B::South), [K::Space]);
        assert_eq!(map(Ctx::Field, B::East), [K::ShiftLeft]);
        assert_eq!(map(Ctx::Field, B::North), [K::KeyB]);
        assert!(keys_for(Ctx::Field, Source::Button(B::North), false, &mut 0).is_empty());
        assert_eq!(map(Ctx::Field, B::LeftTrigger), [K::KeyQ]);
        assert_eq!(map(Ctx::Field, B::RightTrigger), [K::KeyE]);
        assert_eq!(map(Ctx::Field, B::RightThumb), [K::KeyR]);
        assert_eq!(map(Ctx::Field, B::West), [K::KeyT]);
        assert_eq!(map(Ctx::Field, B::DPadLeft), [K::ArrowLeft]);
        assert_eq!(keys_for(Ctx::Field, Source::Stick(Dir::Down), true, &mut 0), [K::ArrowDown]);
        assert_eq!(map(Ctx::Starter, B::West), [K::Digit1]);
        assert_eq!(map(Ctx::Starter, B::North), [K::Digit2]);
        assert_eq!(map(Ctx::Starter, B::East), [K::Digit3]);
        assert_eq!(map(Ctx::Starter, B::South), [K::Space]);
        assert_eq!(map(Ctx::Dialogue, B::South), [K::Space]);
        assert_eq!(map(Ctx::Dialogue, B::East), [K::Space]);
        assert_eq!(map(Ctx::Choice, B::South), [K::Digit1]);
        assert_eq!(map(Ctx::Choice, B::East), [K::Digit2]);
        let fight = Ctx::Battle { over: false };
        assert_eq!(map(fight, B::South), [K::Digit1]);
        assert_eq!(map(fight, B::East), [K::Digit2]);
        assert_eq!(map(fight, B::West), [K::Digit3]);
        assert_eq!(map(fight, B::North), [K::Digit4]);
        assert_eq!(map(fight, B::LeftTrigger), [K::KeyC]);
        assert_eq!(map(fight, B::RightTrigger), [K::Digit5]);
        assert_eq!(map(fight, B::RightThumb), [K::KeyR]);
        assert_eq!(map(fight, B::Select), [K::Escape]);
        assert!(map(fight, B::DPadUp).is_empty());
        // RT opens the team chooser; in it the D-pad moves, A sends out, B goes back (D-42).
        assert_eq!(map(fight, B::RightTrigger2), [K::Digit6]);
        assert_eq!(map(Ctx::BattleTeam, B::South), [K::Space]);
        assert_eq!(map(Ctx::BattleTeam, B::East), [K::ShiftLeft]);
        assert_eq!(map(Ctx::BattleTeam, B::DPadDown), [K::ArrowDown]);
        assert_eq!(map(Ctx::Battle { over: true }, B::South), [K::Escape]);
        assert_eq!(map(Ctx::Menu, B::East), [K::Tab]);
        // Outside battle View is the tap/hold gesture (view_gesture), so it maps to nothing on
        // press; in battle it still leaves the battle (asserted above).
        assert!(map(Ctx::Field, B::Select).is_empty());
        assert!(map(Ctx::Starter, B::Select).is_empty());
        for ctx in [Ctx::Field, Ctx::Starter, Ctx::Dialogue, Ctx::Choice, fight, Ctx::Menu, Ctx::StartMenu] {
            // Menu opens and closes the start menu where you can walk; elsewhere it is the settings key.
            let want = if matches!(ctx, Ctx::Field | Ctx::StartMenu) { K::Enter } else { K::Tab };
            assert_ne!(map(Ctx::SaveQuestion, B::Start), [K::Enter], "Menu never answers SAVE's question");
            assert_eq!(map(ctx, B::Start), [want], "{ctx:?}");
            // Nothing on a controller may reach Escape outside battle: at top level it quits the game.
            for b in BUTTONS {
                assert!(!map(ctx, b).contains(&K::Escape) || matches!(ctx, Ctx::Battle { .. }), "{ctx:?} {b:?}");
            }
        }
    }

    #[test]
    fn settings_cursor_wraps_and_a_presses_the_selected_row() {
        let mut row = 0;
        keys_for(Ctx::Menu, Source::Button(B::DPadUp), true, &mut row);
        assert_eq!(row, MENU_ROWS.len() - 1);
        keys_for(Ctx::Menu, Source::Stick(Dir::Down), true, &mut row);
        assert_eq!(row, 0);
        row = 12;
        assert_eq!(keys_for(Ctx::Menu, Source::Button(B::South), true, &mut row), [MENU_ROWS[12].0]);
    }

    #[test]
    fn view_tap_toggles_the_text_box_and_hold_switches_fullscreen() {
        let (mut since, mut fired) = (None, false);
        // Tap: press, release before the hold time -> F1 once, on release.
        assert_eq!(view_gesture(&mut since, &mut fired, true, true, false, 10.0), None);
        assert_eq!(view_gesture(&mut since, &mut fired, false, true, false, 10.3), None);
        assert_eq!(view_gesture(&mut since, &mut fired, false, false, false, 10.4), Some(KeyCode::F1));
        assert_eq!(view_gesture(&mut since, &mut fired, false, false, false, 10.5), None);
        // Hold: F12 once when the hold time passes, nothing on release.
        assert_eq!(view_gesture(&mut since, &mut fired, true, true, false, 20.0), None);
        assert_eq!(view_gesture(&mut since, &mut fired, false, true, false, 20.0 + VIEW_HOLD_SECS), Some(KeyCode::F12));
        assert_eq!(view_gesture(&mut since, &mut fired, false, true, false, 22.0), None);
        assert_eq!(view_gesture(&mut since, &mut fired, false, false, false, 22.1), None);
        // A press that starts in battle (View leaves the battle) arms nothing, even held long.
        assert_eq!(view_gesture(&mut since, &mut fired, true, true, true, 30.0), None);
        assert_eq!(view_gesture(&mut since, &mut fired, false, true, false, 32.0), None);
        assert_eq!(view_gesture(&mut since, &mut fired, false, false, false, 32.1), None);
    }

    #[test]
    fn settings_screen_lists_every_row_once_and_fullscreen_is_reachable() {
        let pad = Pad { connected: true, active: true, ..Default::default() };
        for keyboard in [false, true] {
            let text = settings_text(&pad, |_| false, false, keyboard);
            for (key, label) in MENU_ROWS {
                // Action rows (I'm stuck) show no ON / OFF.
                let want = if ACTION_ROWS.contains(&key) { format!(" {label}") } else { format!(" {label}: OFF") };
                assert_eq!(text.matches(&want).count(), 1, "{label} (keyboard: {keyboard})");
            }
        }
        let text = settings_text(&pad, |_| false, false, false);
        for (key, label) in MENU_ROWS {
            let want = if ACTION_ROWS.contains(&key) { format!(" {label}") } else { format!(" {label}: OFF") };
            assert_eq!(text.matches(&want).count(), 1, "{label}");
        }
        let row = MENU_ROWS.iter().position(|(k, _)| *k == KeyCode::KeyF).expect("fullscreen row");
        let mut cursor = row;
        assert_eq!(keys_for(Ctx::Menu, Source::Button(B::South), true, &mut cursor), [KeyCode::KeyF]);
    }

    #[test]
    fn left_and_right_jump_between_the_settings_columns() {
        let n = MENU_ROWS.len(); // 23: left column rows 0-11, right column rows 12-22
        let half = n.div_ceil(2);
        assert_eq!(menu_move(0, n, Dir::Right), half, "top left -> top right");
        assert_eq!(menu_move(half, n, Dir::Left), 0, "top right -> top left");
        assert_eq!(menu_move(3, n, Dir::Left), 3 + half, "left from the left column wraps to the right");
        assert_eq!(menu_move(half - 1, n, Dir::Right), n - 1, "the left column's extra row -> right's last");
        assert_eq!(menu_move(n - 1, n, Dir::Right), n - 1 - half, "same line, other column");
        assert_eq!(menu_move(0, n, Dir::Up), n - 1, "up from the top wraps");
        assert_eq!(menu_move(n - 1, n, Dir::Down), 0, "down from the bottom wraps");
        for row in 0..n {
            for d in [Dir::Left, Dir::Right] {
                let there = menu_move(row, n, d);
                assert!(there < n);
                if row != half - 1 || n % 2 == 0 {
                    assert_eq!(menu_move(there, n, d), row, "two jumps come back (row {row})");
                }
            }
        }
        // The controller's D-pad left/right go through the same step and press no key.
        let mut cursor = 2;
        assert!(keys_for(Ctx::Menu, Source::Button(B::DPadRight), false, &mut cursor).is_empty());
        assert_eq!(cursor, 2 + half);
    }

    #[test]
    fn keyboard_settings_show_each_rows_key() {
        let pad = Pad::default();
        let text = settings_text(&pad, |k| k == KeyCode::Digit7, false, true);
        assert!(text.contains("> 1  Camera rotation: OFF"), "{text}");
        assert!(text.contains("7  Music: ON") && text.contains("F  Fullscreen: OFF"));
        assert!(text.contains("Arrows: Select   Enter: Toggle   Tab / Esc: Close"));
        assert!(text.contains("R: Start a new game"));
    }

    #[test]
    fn game_speed_cycles_and_the_left_stick_click_changes_it() {
        assert_eq!(super::super::next_game_speed(1), 2);
        assert_eq!(super::super::next_game_speed(2), 4);
        assert_eq!(super::super::next_game_speed(4), 1);
        assert_eq!(super::super::next_game_speed(3), 1, "an unknown value goes back to 1x");
        let mut cursor = 0;
        assert!(keys_for(Ctx::Field, Source::Button(B::LeftThumb), false, &mut cursor).is_empty(), "an L3 click does nothing");
        let (mut since, mut fired) = (None, false);
        assert!(!super::speed_hold(&mut since, &mut fired, true, 1.0));
        assert!(!super::speed_hold(&mut since, &mut fired, true, 1.3), "a short press is not a hold");
        assert!(!super::speed_hold(&mut since, &mut fired, false, 1.35));
        assert!(!super::speed_hold(&mut since, &mut fired, true, 2.0));
        assert!(super::speed_hold(&mut since, &mut fired, true, 2.0 + super::SPEED_HOLD_SECS), "a half-second hold changes speed");
        assert!(!super::speed_hold(&mut since, &mut fired, true, 3.5), "once per hold");
        assert!(keys_for(Ctx::Battle { over: false }, Source::Button(B::LeftThumb), false, &mut cursor).is_empty());
        // A saved game speed is ignored and dropped on the next save (D-24).
        let dir = std::env::temp_dir().join(format!("fr3d-speed-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let ini = dir.join("config.ini");
        std::fs::write(&ini, "[Prototype]\ngame_speed=4\nroaming=1\n").unwrap();
        let prefs = super::super::Preferences::load(ini.clone());
        assert_eq!(prefs.game_speed, 1);
        prefs.save();
        assert!(!std::fs::read_to_string(&ini).unwrap().contains("game_speed"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn prompts_name_the_buttons_the_mapping_uses() {
        let pad = Pad { connected: true, active: true, ..Default::default() };
        assert_eq!(starter_choices(&pad), "Choose your partner:   X  Bulbasaur     Y  Charmander     B  Squirtle");
        assert_eq!(choice_text(&pad, "Take it?\n\n1: Yes    2: No"), "Take it?\n\nA: Yes    B: No");
        assert!(field_controls(&pad, true).contains("A: Interact") && field_controls(&pad, true).contains("Y: Rival battle"));
        let ps = Pad { connected: true, active: true, style: Style::PlayStation, ..Default::default() };
        assert_eq!(continue_hint(&ps), "Cross: Continue");
        assert_eq!(MOVE_BUTTONS.map(|b| button_name(Style::Xbox, b)), ["A", "B", "X", "Y"]);
    }
}

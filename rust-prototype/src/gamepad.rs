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

/// Battle move slots 1-4 in controller order.
/// In battle, the button that throws a POKé BALL (the keyboard's C) and the one that runs (5). The owner's
/// choice for 0.8.0: RB throws, LB runs. The binding, the battle's prompts and help line, the controller routes
/// and their tests all read these two, so a change is one line here.
pub(super) const BATTLE_BALL_BUTTON: GamepadButton = GamepadButton::RightTrigger;
pub(super) const BATTLE_RUN_BUTTON: GamepadButton = GamepadButton::LeftTrigger;
/// In the battle's team chooser, held with a Pokemon's button this shows that Pokemon's stats (BL-3266); the keyboard's I.
pub(super) const STATS_BUTTON: GamepadButton = GamepadButton::LeftTrigger2;
/// In battle, the MEGA EVOLUTION button (the keyboard's M): the D-pad's up, which the battle's row does nothing with (a stick's up is
/// not it: a nudge must not light it).
pub(super) const BATTLE_MEGA_BUTTON: GamepadButton = GamepadButton::DPadUp;
pub(super) const MOVE_BUTTONS: [GamepadButton; 4] =
    [GamepadButton::South, GamepadButton::East, GamepadButton::West, GamepadButton::North];

/// Direct buttons for a row of choices that also has a cursor (design CONTROLLER-direct-buttons.md, CB-2):
/// the first to the sixth choice. Never A or B: on such a row A takes the highlighted choice and B goes back.
pub(super) const CHOICE_BUTTONS: [GamepadButton; 6] = [
    GamepadButton::West,
    GamepadButton::North,
    GamepadButton::LeftTrigger,
    GamepadButton::RightTrigger,
    GamepadButton::LeftTrigger2,
    GamepadButton::RightTrigger2,
];
/// The team chooser's direct buttons: the first to the fifth Pokemon that can be sent in, in list order (X, Y, LB, RB, RT; LT is
/// the stats button). Not keys of a keyboard: each stands for "the nth button's Pokemon", whichever slot that is.
pub(super) const SEND_BUTTONS: [GamepadButton; 5] = [
    GamepadButton::West,
    GamepadButton::North,
    GamepadButton::LeftTrigger,
    GamepadButton::RightTrigger,
    GamepadButton::RightTrigger2,
];
pub(super) const SEND_JUMP: [KeyCode; 5] = [KeyCode::F15, KeyCode::F16, KeyCode::F17, KeyCode::F18, KeyCode::F19];
/// "Forget which move?": the keys the first four direct buttons stand for. Not keys of a keyboard: they
/// move the highlight to that move, and a second press forgets it (CB-4: forgetting cannot be undone).
pub(super) const FORGET_JUMP: [KeyCode; 4] = [KeyCode::F21, KeyCode::F22, KeyCode::F23, KeyCode::F24];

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

/// D-50: the deliberate keyboard-only actions, in one place (each with its reason). Every other action of
/// every screen has a controller route, checked by the tests in controller_routes.rs.
#[cfg_attr(not(test), allow(dead_code))] // read by the tests in controller_routes.rs
pub(super) const KEYBOARD_ONLY: [(KeyCode, &str); 0] = [];

#[cfg(test)]
#[path = "controller_routes.rs"]
mod controller_routes;

/// D-50: the keyboard keys a shown text names, for the check that a screen on controller prompts names
/// none. A key word used as a key ("Space: Interact", "Space / Enter", "arrows + Space", "Press Esc", or
/// alone as a glyph), not as an ordinary word ("Enter the houses"); a text made only of one-letter keys
/// ("Q / E", "T"); a key before a colon ("1: Yes") or before a battle button's two spaces ("1  TACKLE").
/// A, B, X and Y are controller buttons and never count.
pub(super) fn keyboard_keys_named(text: &str) -> Vec<String> {
    const WORDS: [&str; 18] = [
        "Space", "Enter", "Shift", "Esc", "Tab", "Backspace", "WASD", "F1", "F5", "F11", "F12", "Alt", "Arrows", "arrows", "PageDown", "Left", "Right", "Mouse",
    ];
    let pad_letter = |k: &str| ["A", "B", "X", "Y"].contains(&k);
    let mut out: Vec<String> = Vec::new();
    for w in WORDS {
        for (i, _) in text.match_indices(w) {
            let (before, after) = (&text[..i], &text[i + w.len()..]);
            let whole = !before.chars().last().is_some_and(char::is_alphanumeric) && !after.chars().next().is_some_and(char::is_alphanumeric);
            let after = after.trim_start_matches(' ');
            let before = before.trim_end_matches(' ');
            let as_key = text.trim() == w
                || after.starts_with([':', '/', '+'])
                || before.ends_with(['/', '+'])
                || before.ends_with("Press")
                || before.ends_with("press")
                || before.ends_with("Hold");
            if whole && as_key {
                out.push(w.to_string());
            }
        }
    }
    let tokens: Vec<&str> = text.split(|c: char| c.is_whitespace() || c == '/').filter(|w| !w.is_empty()).collect();
    if !tokens.is_empty() && tokens.iter().all(|k| k.chars().count() == 1 && k.chars().all(char::is_alphabetic)) {
        out.extend(tokens.iter().filter(|k| !pad_letter(k)).map(|k| k.to_string()));
    }
    for w in text.split_whitespace() {
        if let Some(k) = w.strip_suffix(':').filter(|k| k.chars().count() == 1 && !pad_letter(k)) {
            out.push(k.to_string());
        }
    }
    for line in text.lines() {
        if let Some((k, _)) = line.split_once("  ").filter(|(k, _)| k.chars().count() == 1 && !pad_letter(k)) {
            out.push(k.to_string());
        }
    }
    out.sort();
    out.dedup();
    out
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
enum Source {
    Button(GamepadButton),
    Stick(Dir),
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Ctx {
    Menu,
    Battle { over: bool },
    /// A page of a person's words in a battle that waits for the button (OAK's lessons, BL-3188): A and B pass it, as
    /// FireRed's text printer takes A or B; nothing else acts while it is up.
    BattlePage,
    /// The battle's team chooser (D-42): D-pad and A pick, B goes back; X, Y, LB, RB, LT, RT send in the
    /// first to the sixth Pokémon (CB-3).
    BattleTeam,
    /// The team chooser of the battle (a switch, or an item's target): the same keys, but X, Y, LB, RB, RT are the first to the fifth
    /// Pokemon the chooser has a button for (`SEND_BUTTONS`), whichever slots those are.
    BattleSend,
    /// "Forget which move?": D-pad and A pick, B highlights "Do not learn"; X, Y, LB, RB highlight a move,
    /// and the same button again forgets it (CB-4).
    BattleLearn,
    /// A battle's YES/NO ("Use next POKéMON?", "Will X change POKéMON?"): D-pad left/right moves the cursor, A answers the lit one,
    /// B is NO. (Before, the plain battle keys gave A the key 1 = YES whatever the cursor said.)
    BattleAsk,
    /// SAVE's question in the start menu: D-pad moves, A answers, B and Menu go back (Menu never answers YES).
    SaveQuestion,
    /// The start menu (BL-2977): D-pad moves, A chooses, B closes, X party order, Menu closes.
    StartMenu,
    /// The launcher (BL-3014): D-pad moves, A and Menu choose, B goes back, X deletes on LOAD GAME (H-18).
    Launcher,
    /// Oak's welcome (0.10.0 S-3): D-pad moves, A is A, B is B; on the name entry B deletes, Y changes the page and
    /// Menu finishes, as on the nickname screen.
    Welcome,
    /// A list a script asks (choice_list.rs, LP-6): the D-pad and the stick move the cursor, A chooses, B backs out where the
    /// list lets B answer (`back`); a two-row list (the Yes / No) keeps its direct button: X is the second row, NO (`direct`).
    List { back: bool, direct: bool },
    /// The boxes (the PC's storage, or the POKeDEX-less POKeMON screen's BOXES): the D-pad moves the cursor, A chooses, B goes
    /// back one level (puts a held one down, shuts the action list, then leaves the boxes), LB and RB change the box. Without
    /// its own context the boxes read as a line of words (A and B both Space), and B could never back out (BL-3259). The BAG that
    /// picks GIVE's item for them reads these buttons too.
    Boxes,
    /// The POKeMON screen a script opened and waits on: its chooser (ChoosePartyMon, the Day Care's ChooseSendDaycareMon, a trade's,
    /// the Move Reminder's ChooseMonForMoveRelearner, the move tutor's ChooseMonForMoveTutor), the Move Deleter's and the Move
    /// Reminder's move lists, and a script's name entry. The D-pad moves, A chooses, B cancels (FireRed's B: the script gets "nothing
    /// chosen"; on the name entry B deletes), Y opens the BOXES where the screen offers them (a trade's chooser under rules that have
    /// them), LB and RB step through the team. With the script running under it the screen read as a line of words: B was A and chose
    /// the highlighted Pokemon, and Y did nothing.
    Chooser,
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
    /// Highlighted OPTION row (an index into option_screen's rows, all groups in order).
    pub row: usize,
    held: HashMap<(Entity, Source), Vec<KeyCode>>,
    sticks: HashMap<Entity, [bool; 4]>,
    /// Keys the physical keyboard currently holds (from real KeyboardInput messages only).
    physical: HashSet<KeyCode>,
    /// Outside battle View is a gesture: tap = SELECT (N), hold = F12 (fullscreen); LT is the text box (F1).
    /// When the current press started (seconds), and whether its hold already fired.
    view_since: Option<f32>,
    view_fired: bool,
    /// L3 held for game speed (D-24): when the hold started, and whether it already fired.
    speed_since: Option<f32>,
    speed_fired: bool,
    /// Both sticks pressed in: since when, and whether the report (F8) has fired for this hold (RP-1).
    report_since: Option<f32>,
    report_fired: bool,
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
    /// This frame's OPTION row to change (its settings key), from A, left, right, Space or Enter. Only
    /// OPTION changes settings: the old Settings screen's number and letter keys are gone (D-101).
    pub option_pick: Option<KeyCode>,
    /// Which way a left or right press changed the row (-1, +1); 0 for A, Space and Enter (a volume row steps up and
    /// comes round).
    pub option_dir: i8,
}

impl Pad {
    /// Prompts should name controller buttons rather than keyboard keys.
    pub fn shows_pad(&self) -> bool {
        (self.active && self.connected) || prompts_forced().is_some()
    }
    /// The controller's style whose names are shown (the forced one in a hidden run).
    pub fn style_in_use(&self) -> Style {
        prompts_forced().unwrap_or(self.style)
    }
    /// On-screen name of a controller button for the controller in use.
    pub fn name(&self, b: GamepadButton) -> &'static str {
        button_name(prompts_forced().unwrap_or(self.style), b)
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

/// The keys a controller button stands for on the screen `context` says is up (what a test presses as a controller player does).
#[cfg(test)]
pub(super) fn button_keys(ctx: Ctx, button: GamepadButton) -> Vec<KeyCode> {
    keys_for(ctx, Source::Button(button), false, &mut 0)
}

/// Keys a newly pressed controller input stands for on the current screen.
fn keys_for(ctx: Ctx, source: Source, battle_slice: bool, row: &mut usize) -> Vec<KeyCode> {
    use GamepadButton as B;
    if source == Source::Button(BATTLE_MEGA_BUTTON) && matches!(ctx, Ctx::Battle { over: false }) {
        return vec![KeyCode::KeyM];
    }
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
            Ctx::Field | Ctx::StartMenu | Ctx::Launcher | Ctx::Welcome => KeyCode::Enter,
            Ctx::SaveQuestion => KeyCode::Backspace,
            _ => KeyCode::Tab,
        }];
    }
    match ctx {
        Ctx::Menu => match button {
            B::South => vec![super::option_screen::at(*row).key],
            B::LeftTrigger => {
                *row = super::option_screen::change_group(*row, -1);
                vec![]
            }
            B::RightTrigger => {
                *row = super::option_screen::change_group(*row, 1);
                vec![]
            }
            // LT: the HELP SYSTEM (RT is a letter or a row of these screens).
            B::LeftTrigger2 => vec![super::help_screen::HELP_KEY],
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
            b if b == BATTLE_BALL_BUTTON => vec![KeyCode::KeyC],
            b if b == BATTLE_RUN_BUTTON => vec![KeyCode::Digit5],
            B::RightTrigger2 => vec![KeyCode::Digit6],
            B::LeftTrigger2 => vec![KeyCode::Digit7],
            B::RightThumb => vec![KeyCode::KeyR],
            B::Select => vec![KeyCode::Escape],
            _ => vec![],
        },
        Ctx::BattlePage => match button {
            B::South | B::East => vec![KeyCode::Space],
            _ => vec![],
        },
        Ctx::SaveQuestion => match button {
            B::RightTrigger2 => vec![super::team_screen::NICKNAME_KEY],
            B::South => vec![KeyCode::Space],
            B::East => vec![KeyCode::Backspace],
            // SAVE's save to write (H-6): LB and RB, as Q and E.
            B::LeftTrigger => vec![KeyCode::KeyQ],
            B::RightTrigger => vec![KeyCode::KeyE],
            _ => vec![],
        },
        Ctx::Launcher => match button {
            B::South => vec![KeyCode::Space],
            B::East => vec![KeyCode::Backspace],
            B::West => vec![KeyCode::Delete],
            _ => vec![],
        },
        Ctx::Welcome => match button {
            B::LeftTrigger2 => vec![super::help_screen::HELP_KEY],
            B::South => vec![KeyCode::Space],
            B::East => vec![KeyCode::Backspace],
            B::North => vec![KeyCode::KeyB],
            _ => vec![],
        },
        Ctx::StartMenu => match button {
            // RT: the HELP SYSTEM, FireRed's R button (help_screen::over_screens).
            B::RightTrigger2 => vec![super::team_screen::NICKNAME_KEY],
            B::South => vec![KeyCode::Space],
            B::East => vec![KeyCode::Backspace],
            B::West => vec![KeyCode::KeyT],
            _ => vec![],
        },
        Ctx::BattleTeam => match button {
            B::South => vec![KeyCode::Space],
            B::East => vec![KeyCode::ShiftLeft],
            B::West => vec![KeyCode::Digit1],
            B::North => vec![KeyCode::Digit2],
            B::LeftTrigger => vec![KeyCode::Digit3],
            B::RightTrigger => vec![KeyCode::Digit4],
            B::LeftTrigger2 => vec![KeyCode::KeyI],
            B::RightTrigger2 => vec![KeyCode::Digit6],
            _ => vec![],
        },
        Ctx::BattleSend => match button {
            B::South => vec![KeyCode::Space],
            B::East => vec![KeyCode::ShiftLeft],
            B::LeftTrigger2 => vec![KeyCode::KeyI],
            b => SEND_BUTTONS.iter().position(|s| *s == b).map(|i| vec![SEND_JUMP[i]]).unwrap_or_default(),
        },
        Ctx::BattleAsk => match button {
            B::South => vec![KeyCode::Space],
            B::East => vec![KeyCode::ShiftLeft],
            _ => vec![],
        },
        Ctx::BattleLearn => match button {
            B::South => vec![KeyCode::Space],
            B::East => vec![KeyCode::ShiftLeft],
            B::West => vec![FORGET_JUMP[0]],
            B::North => vec![FORGET_JUMP[1]],
            B::LeftTrigger => vec![FORGET_JUMP[2]],
            B::RightTrigger => vec![FORGET_JUMP[3]],
            _ => vec![],
        },
        Ctx::List { back, direct } => match button {
            B::South => vec![KeyCode::Space],
            B::East if back => vec![KeyCode::Backspace],
            B::West if direct => vec![KeyCode::Digit2],
            _ => vec![],
        },
        Ctx::Boxes => match button {
            B::RightTrigger2 => vec![super::team_screen::NICKNAME_KEY],
            B::South => vec![KeyCode::Space],
            B::East => vec![KeyCode::ShiftLeft],
            B::LeftTrigger => vec![KeyCode::KeyQ],
            B::RightTrigger => vec![KeyCode::KeyE],
            _ => vec![],
        },
        // The POKeMON screen's own keys, as it reads them opened from the field (A Space, B Shift, Y the BOXES key, LB / RB), and none
        // of the field's: no camera, no game speed, no text box, no X to close (the script, not X, opened it). Menu stays OPTION.
        Ctx::Chooser => match button {
            // HELP over the team's list and a name entry a script opened.
            B::LeftTrigger2 => vec![super::help_screen::HELP_KEY],
            B::South => vec![KeyCode::Space],
            B::East => vec![KeyCode::ShiftLeft],
            B::North => vec![KeyCode::KeyX],
            B::LeftTrigger => vec![KeyCode::KeyQ],
            B::RightTrigger => vec![KeyCode::KeyE],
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
            // Y: the practice battle (when on) in the field, BOXES on the POKéMON screen (BL-3011).
            B::North if battle_slice => vec![KeyCode::KeyB, KeyCode::KeyX],
            B::North => vec![KeyCode::KeyX],
            B::LeftTrigger => vec![KeyCode::KeyQ],
            B::RightTrigger => vec![KeyCode::KeyE],
            B::RightThumb => vec![KeyCode::KeyR],
            // RT: NICKNAME on the POKéMON screen's list (team_screen.rs NICKNAME_KEY).
            B::RightTrigger2 if ctx == Ctx::Field => vec![super::team_screen::NICKNAME_KEY],
            // LT hides or shows the field's text box (F1). SELECT is the pad's View button (a tap, `view_gesture`), as FireRed has it.
            B::LeftTrigger2 if ctx == Ctx::Field => vec![KeyCode::F1],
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

/// How long both sticks are held in to report a problem (RP-1).
pub(super) const REPORT_HOLD_SECS: f32 = 1.0;
/// Both sticks held in for a second, anywhere: F8, report a problem (RP-1). Fires once per hold.
fn report_hold(since: &mut Option<f32>, fired: &mut bool, held: bool, now: f32) -> bool {
    if !held {
        *since = None;
        *fired = false;
        return false;
    }
    let t0 = *since.get_or_insert(now);
    if !*fired && now - t0 >= REPORT_HOLD_SECS {
        *fired = true;
        return true;
    }
    false
}

/// How long View must be held (outside battle) to switch fullscreen instead of the text box.
pub(super) const VIEW_HOLD_SECS: f32 = 0.7;

/// The View gesture outside battle. `pressed_now` is true on the frame View goes down; `held` while
/// it stays down. Returns the key to tap this frame: F12 once the hold passes VIEW_HOLD_SECS,
/// or SELECT's key (the party switch, the BAG's move, the key item on SELECT) on a release before that. A press that began in battle (where View leaves the battle)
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
            (!*fired).then_some(super::team_screen::SELECT_KEY)
        }
        _ => None,
    }
}

fn dir_keys(ctx: Ctx, d: Dir, row: &mut usize) -> Vec<KeyCode> {
    match ctx {
        // OPTION: up and down move in the group; left and right change the value.
        Ctx::Menu => match d {
            Dir::Up => {
                *row = super::option_screen::step(*row, -1);
                vec![]
            }
            Dir::Down => {
                *row = super::option_screen::step(*row, 1);
                vec![]
            }
            // A row that does something once (I'M STUCK, RETURN TO TITLE ...) has no value to change: Left and Right do nothing on it.
            Dir::Left | Dir::Right if super::option_screen::is_action(*row) => vec![],
            Dir::Left | Dir::Right => vec![super::option_screen::at(*row).key],
        },
        // CH-5 (a): left and right step the selected ball on the battle's row; up and down do nothing there.
        Ctx::Battle { over: false } => match d {
            Dir::Left | Dir::Right => vec![arrow(d)],
            _ => vec![],
        },
        Ctx::Battle { .. } | Ctx::BattlePage => vec![],
        _ => vec![arrow(d)],
    }
}

pub(super) fn context(
    p: &Preferences,
    s: &Simulation,
    battle: &battle_screen::Screen,
    field: &field_screen::Field,
    session: &persistence::Session,
    menu: &super::start_menu::StartMenu,
    launcher: &super::launcher::Launcher,
    boxes: &super::boxes_screen::BoxesScreen,
    team: &super::team_screen::Team,
    page_waits: bool,
) -> Ctx {
    if menu.help_showing {
        // the HELP SYSTEM is up over whatever it was opened on: the directions, A and B
        Ctx::List { back: true, direct: false }
    } else if p.menu {
        Ctx::Menu
    } else if launcher.asking() {
        // The launcher's questions and RETURN TO TITLE's, as SAVE's: B and Menu never answer YES.
        Ctx::SaveQuestion
    } else if launcher.open {
        Ctx::Launcher
    } else if menu.open && menu.asking.is_some() {
        Ctx::SaveQuestion
    } else if menu.open {
        Ctx::StartMenu
    } else if boxes.open || boxes.bag_pick {
        // The BAG that picks GIVE's item for the boxes reads the same buttons (B back to the boxes, LB and RB the pockets): opened from the
        // PC, a script waits under it, and as a line of words its B was A and gave the item (BUG-166059b4's exits).
        Ctx::Boxes
    } else if team.open && field.active() && !battle.active {
        // The POKeMON screen a script opened and waits on (its chooser, a move list, a name entry; the boxes a trade's chooser opens are
        // above): its own buttons. With the script running under it, it read as a line of words and B chose the highlighted Pokemon.
        Ctx::Chooser
    } else if battle.active && !battle.learn.is_empty() {
        Ctx::BattleLearn
    } else if battle.active && battle.use_next.as_ref().is_some_and(|u| u.answer.is_none()) {
        Ctx::BattleAsk
    } else if battle.active && battle.item_move.is_none() && battle.team.is_some() {
        Ctx::BattleSend
    } else if battle.active && (battle.bag.is_some() || battle.item_move.is_some()) {
        Ctx::BattleTeam
    } else if battle.active && page_waits {
        Ctx::BattlePage
    } else if battle.active {
        Ctx::Battle { over: battle.battle.winner.is_some() }
    } else if field.active() && field.wants_choice() {
        let list = field.choice();
        Ctx::List { back: list.is_some_and(|l| l.b_answers()), direct: list.is_some_and(|l| l.direct_keys()) }
    } else if field.active() && field.item_pc_asking() {
        // How many, and YES / NO, of the player's PC: the directions, A and B, as a list that B answers.
        Ctx::List { back: true, direct: false }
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
/// `--pad-prompts` and `--ps-prompts` (pictures only): prompts name controller buttons although no
/// controller is in use, with Xbox or PlayStation names, so a hidden run can show every battle state as a
/// controller player sees it.
pub(super) fn prompts_forced() -> Option<Style> {
    static FORCED: std::sync::OnceLock<Option<Style>> = std::sync::OnceLock::new();
    *FORCED.get_or_init(|| {
        std::env::args().find_map(|a| match a.as_str() {
            "--pad-prompts" => Some(Style::Xbox),
            "--ps-prompts" => Some(Style::PlayStation),
            _ => None,
        })
    })
}

pub(super) fn controllers_ignored() -> bool {
    static IGNORED: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *IGNORED.get_or_init(|| std::env::args().any(|a| a == "--ignore-controllers"))
}

/// `--pad-smoke` (BL-3075): the game reads only the controller the smoke itself makes, which the smoke
/// names here when it connects it. Every other smoke ignores controllers altogether; this one cannot, so
/// without this a controller on the test PC (the owner's own, plugged in) changed its result.
static SMOKE_PAD: std::sync::Mutex<Option<Entity>> = std::sync::Mutex::new(None);
fn own_pad_only() -> bool {
    static OWN: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *OWN.get_or_init(|| std::env::args().any(|a| a == "--pad-smoke"))
}
/// Whether the game reads this controller: none in a run that ignores controllers; in the controller
/// smoke only the smoke's own (`own`); otherwise every one.
fn pad_is_read(entity: Entity, ignored: bool, own_only: bool, own: Option<Entity>) -> bool {
    !ignored && (!own_only || own == Some(entity))
}

pub(super) fn translate(
    pads: Query<(Entity, &Gamepad)>,
    mut keys: ResMut<ButtonInput<KeyCode>>,
    mut pad: ResMut<Pad>,
    state: (Res<Preferences>, Res<Simulation>, Res<battle_screen::Screen>, Res<field_screen::Field>, Res<persistence::Session>, Res<super::start_menu::StartMenu>, Res<super::launcher::Launcher>, Res<super::battle_director::Director>),
    mut keyboard: MessageReader<KeyboardInput>,
    mut focus_lost: MessageReader<KeyboardFocusLost>,
    mut mouse: (ResMut<ButtonInput<MouseButton>>, ResMut<AccumulatedMouseMotion>),
    (window, time, report, welcome): (Query<&Window, With<PrimaryWindow>>, Res<Time>, Res<super::report::ReportScreen>, Res<super::welcome_screen::WelcomeScreen>),
    (shop, boxes, team): (Res<super::shop_screen::ShopScreen>, Res<super::boxes_screen::BoxesScreen>, Res<super::team_screen::Team>),
) {
    let (p, s, battle, field, session, menu, launcher, director) = state;
    let pad = &mut *pad;
    pad.option_pick = None;
    pad.option_dir = 0;
    let own = *SMOKE_PAD.lock().unwrap_or_else(|e| e.into_inner());
    let read = |e: Entity| pad_is_read(e, controllers_ignored(), own_pad_only(), own);
    pad.connected = pads.iter().any(|(e, _)| read(e));
    // The report screen (RP-7) reads the controller as the start menu does: D-pad, A, B.
    // The report screen (RP-7) and Oak's welcome (S-3) take the keys over everything else.
    // The shop (S-6) is a screen of its own over a waiting script: it reads the buttons as the Bag does (the field's).
    let ctx = if report.open { Ctx::StartMenu } else if welcome.open_now() { Ctx::Welcome } else if shop.shop.open { Ctx::Field } else { context(&p, &s, &battle, &field, &session, &menu, &launcher, &boxes, &team, director.waiting_for_button()) };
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
    for (entity, gamepad) in pads.iter().filter(|(e, _)| read(*e)) {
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
    for act in &out.act {
        match *act {
            Act::Key { key, still_down } => {
                keys.press(key);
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
    // View outside battle: a tap is SELECT (N), a hold switches fullscreen (F12). LT hides/shows the text box.
    let view = Source::Button(GamepadButton::Select);
    let view_held = down.iter().any(|(_, s)| *s == view);
    let view_pressed_now = down.iter().any(|k| k.1 == view && !pad.held.contains_key(k));
    let in_battle = matches!(ctx, Ctx::Battle { .. } | Ctx::BattlePage | Ctx::BattleTeam | Ctx::BattleSend | Ctx::BattleLearn | Ctx::BattleAsk);
    if let Some(key) = view_gesture(&mut pad.view_since, &mut pad.view_fired, view_pressed_now, view_held, in_battle, time.elapsed_secs()) {
        keys.press(key);
        pad.pulse.push(key);
    }
    // Both sticks held in for a second, on any screen: report a problem (RP-1, F8).
    let l3 = Source::Button(GamepadButton::LeftThumb);
    let r3 = Source::Button(GamepadButton::RightThumb);
    let both = down.iter().any(|(_, s)| *s == l3) && down.iter().any(|(_, s)| *s == r3);
    if report_hold(&mut pad.report_since, &mut pad.report_fired, both, time.elapsed_secs()) {
        keys.press(KeyCode::F8);
        pad.pulse.push(KeyCode::F8);
    }
    // L3 held for half a second changes the game speed while walking (D-24); not while R3 is held too, which
    // is the report's gesture.
    let l3_held = ctx == Ctx::Field && down.iter().any(|(_, s)| *s == l3) && !down.iter().any(|(_, s)| *s == r3);
    if speed_hold(&mut pad.speed_since, &mut pad.speed_fired, l3_held, time.elapsed_secs()) {
        keys.press(KeyCode::KeyZ);
        pad.pulse.push(KeyCode::KeyZ);
    }
    // Press inputs that just went down, mapped for the screen that is showing now.
    let mut fresh: Vec<(Entity, Source)> = down.into_iter().filter(|k| !pad.held.contains_key(k)).collect();
    fresh.sort_by_key(|(e, s)| (e.to_bits(), format!("{s:?}")));
    let mut pad_style = None;
    // The last button seen (owner's Y that does not open the BOXES): each press's button as the pad sent it (an unmapped one reads Other(n))
    // and the key it became on this screen, in the input trail, so one trail from his pad says which button Y is.
    let mut seen: Vec<String> = Vec::new();
    for k in fresh {
        if let Ok((_, gamepad)) = pads.get(k.0) {
            pad_style = Some(style_of(gamepad));
        }
        let mut mapped = keys_for(ctx, k.1, p.battle_slice, &mut pad.row);
        seen.push(format!("pad button {:?} on {:?} -> keys {:?}", k.1, ctx, mapped));
        if ctx == Ctx::Menu {
            if let Some(i) = mapped.iter().position(|key| super::option_screen::all().any(|r| r.key == *key)) {
                pad.option_pick = Some(mapped.remove(i));
            }
        }
        for key in &mapped {
            keys.press(*key);
        }
        pad.held.insert(k, mapped);
    }
    if !seen.is_empty() {
        write_trail(&mut pad.trail, &mut pad.trail_lines, &p.path, &seen);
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
    firered_native_prototype::crash_log::utc_now()
}

fn style_of(gamepad: &Gamepad) -> Style {
    // Sony's USB vendor id; everything else gets Xbox names (XInput / Windows.Gaming.Input pads).
    if gamepad.vendor_id() == Some(0x054C) { Style::PlayStation } else { Style::Xbox }
}

// ------------------------------- on-screen prompts in controller mode -------------------------------


pub(super) fn starter_choices(pad: &Pad) -> String {
    use GamepadButton as B;
    format!(
        "Choose your partner:   {}  Bulbasaur     {}  Charmander     {}  Squirtle",
        pad.name(B::West),
        pad.name(B::North),
        pad.name(B::East)
    )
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
const EXPECTED_CHECKS: usize = 90;

#[derive(Resource)]
pub(super) struct PadSmoke {
    pub enabled: bool,
    report: std::path::PathBuf,
    frame: u32,
    step: usize,
    wait: u32,
    pad: Option<Entity>,
    /// BL-3075: a second controller the game must not read, and whether its A and stick are held yet.
    stray: Option<Entity>,
    stray_held: bool,
    mark: String,
    mark_f: f32,
    mark_n: usize,
    /// BL-3132: the frame a state wait began (its cap counts from here).
    since: u32,
    /// RULES' last row turned round with right: the presses after the first, and the rules before the latest one.
    presses: usize,
    pressed_from: String,
    /// The walk with copied arrows (D-47): direction changes so far, frames showing keyboard prompts,
    /// the first such frame's text, and a copy waiting to be sent after its stick change.
    walk: usize,
    bad: usize,
    first_bad: String,
    late_copy: Option<(KeyCode, f32)>,
    checks: Vec<serde_json::Value>,
    /// D-50 over the whole run: frames in a row on controller prompts, frames scanned, the screens
    /// scanned, and each text that named a keyboard key (with the keys).
    pad_frames: u32,
    scanned: u32,
    screens: std::collections::BTreeSet<&'static str>,
    named: std::collections::BTreeSet<String>,
}

impl PadSmoke {
    pub fn new(enabled: bool, report: std::path::PathBuf) -> Self {
        Self { enabled, report, frame: 0, step: 0, wait: 0, pad: None, stray: None, stray_held: false, mark: String::new(), mark_f: 0., mark_n: 0, since: 0, presses: 0, pressed_from: String::new(), walk: 0, bad: 0, first_bad: String::new(), late_copy: None, checks: vec![], pad_frames: 0, scanned: 0, screens: Default::default(), named: Default::default() }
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

/// BL-3139: the first button that one frame's events change twice (released and pressed, or pressed twice). The game
/// reads only the frame's last value, so the second change is no new press: a smoke must split them over frames.
fn same_button_twice(out: &[RawGamepadEvent]) -> Option<GamepadButton> {
    let mut seen = Vec::new();
    for ev in out {
        if let RawGamepadEvent::Button(x) = ev {
            if seen.contains(&x.button) {
                return Some(x.button);
            }
            seen.push(x.button);
        }
    }
    None
}

/// The controller's way through the summary (SU-1, SU-3): the button, the state of the screen after it, the check's name.
const SUMMARY_WALK: [(GamepadButton, &str, &str); 18] = [
    (GamepadButton::South, "Actions(0)", "A on a card opens its actions"),
    (GamepadButton::South, "Summary(0)", "A on SUMMARY opens INFO"),
    (GamepadButton::RightTrigger, "Summary(1)", "RB turns to the next tab: SKILLS"),
    (GamepadButton::RightTrigger, "Summary(2)", "RB again: MOVES"),
    (GamepadButton::LeftTrigger, "Summary(1)", "LB turns back to SKILLS"),
    (GamepadButton::RightTrigger, "Summary(2)", "RB once more: MOVES"),
    (GamepadButton::South, "MovesMenu(0)", "A on MOVES opens the small menu (MOVE MEMORY is on)"),
    (GamepadButton::East, "Summary(2)", "B closes the small menu"),
    (GamepadButton::DPadDown, "Summary(2)", "down on MOVES moves the highlighted move (its cursor moved), not the Pokemon"),
    (GamepadButton::South, "MovesMenu(0)", "A opens the small menu again"),
    (GamepadButton::DPadDown, "MovesMenu(1)", "down in the menu: FORGET A MOVE"),
    (GamepadButton::South, "Forget(0)", "A on FORGET A MOVE asks which move"),
    (GamepadButton::South, "ForgetAsk(0, true)", "A on the first move asks FireRed's question, YES highlighted"),
    (GamepadButton::South, "Summary(2)", "A on YES forgets the move (one move fewer, on the forgotten list)"),
    (GamepadButton::South, "Summary(2)", "A dismisses the line that says it is forgotten"),
    (GamepadButton::South, "Summary(2)", "with MOVE MEMORY off, A does nothing on MOVES and shows no A prompt"),
    (GamepadButton::East, "Actions(0)", "B leaves the summary"),
    (GamepadButton::East, "List", "B leaves the actions"),
];

pub(super) fn pad_smoke(
    mut t: ResMut<PadSmoke>,
    pad: Res<Pad>,
    pads: Query<(), With<Gamepad>>,
    keys: Res<ButtonInput<KeyCode>>,
    state: (Res<Preferences>, Res<Simulation>, Res<battle_screen::Screen>, ResMut<persistence::Session>, Res<super::start_menu::StartMenu>),
    texts: (
        Query<&Text, With<super::Hud>>,
        Query<&battle_screen::ButtonSpoken>,
        Query<&ChildOf, With<super::Hud>>,
        Query<&Visibility>,
    ),
    mut commands: Commands,
    mut w: Writers,
    (time, option, field_hud): (Res<Time>, Res<super::option_screen::OptionScreen>, Res<super::field_hud::FieldHud>),
    (team, team_shown, boxes): (Res<super::team_screen::Team>, Res<super::pokemon_screen::PokemonScreen>, Res<super::boxes_screen::BoxesScreen>),
    shown_texts: Query<(&Text, &InheritedVisibility, &ComputedNode)>,
    cursor: Single<&bevy::window::CursorOptions, With<PrimaryWindow>>,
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
    // D-50: once controller prompts have been up for a quarter of a second, no shown text names a key.
    t.pad_frames = if pad.shows_pad() { t.pad_frames + 1 } else { 0 };
    // The name entry's letter grid is the screen's own keyboard (the players's letters), not a key prompt: it is not scanned.
    if t.pad_frames > 15 && !team.naming() {
        t.scanned += 1;
        let (p, _, battle, _, menu) = &state;
        t.screens.insert(if p.menu { "OPTION" } else if menu.asking.is_some() { "SAVE question" } else if menu.open { "start menu" } else if battle.active { "battle" } else { "field" });
        for (text, visible, node) in &shown_texts {
            if visible.get() && node.size().x > 0. {
                let keys = keyboard_keys_named(&text.0);
                if !keys.is_empty() {
                    t.named.insert(format!("{:?} names {keys:?}", text.0));
                }
            }
        }
    }
    if t.wait > 0 {
        t.wait -= 1;
        return;
    }
    let (p, s, battle, mut session, menu) = state;
    let hud = texts.0.iter().next().map(|x| x.0.clone()).unwrap_or_default();
    let labels: Vec<String> = texts.1.iter().map(|x| x.0.clone()).collect();
    // The field text box is the Hud text's parent node.
    // The field's place chip and prompt bar (field_hud, D-102); `talk` is the bar's TALK key.
    let bar_shown = field_hud.shown.visible;
    let talk = field_hud.shown.prompts.iter().find(|x| x.1 == "TALK").map_or(String::new(), |x| x.0.clone());
    let bar = format!("{:?}", field_hud.shown.prompts);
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
    // The start menu's highlighted entry (steps 17-18 walk it one entry at a time).
    let entry = menu.current(!session.state.party.is_empty(), session.state.events.flag_get(super::pokedex_screen::POKEDEX_FLAG));
    match step {
        0 if time.elapsed_secs() < input_gate::LAUNCH_SECS + 0.5 => {
            // Connect after the launch window: a pad connected at launch starts on controller prompts.
            t.step = step;
        }
        0 => {
            let e = commands.spawn_empty().id();
            t.pad = Some(e);
            *SMOKE_PAD.lock().unwrap_or_else(|e| e.into_inner()) = Some(e);
            out.push(RawGamepadEvent::Connection(GamepadConnectionEvent::new(e, GamepadConnection::Connected {
                name: "pad-smoke virtual controller".into(),
                vendor_id: None,
                product_id: None,
            })));
            // BL-3075: a second controller, standing for one plugged into the test PC, with A held and its
            // stick pushed right for the whole run. The game must not read it: every check below holds
            // although it is there.
            let stray = commands.spawn_empty().id();
            t.stray = Some(stray);
            out.push(RawGamepadEvent::Connection(GamepadConnectionEvent::new(stray, GamepadConnection::Connected {
                name: "pad-smoke stray controller".into(),
                vendor_id: None,
                product_id: None,
            })));
            t.wait = 4;
        }
        1 if !t.stray_held => {
            // Once the stray is connected: A down and the stick hard right, never released.
            if let Some(stray) = t.stray {
                out.push(RawGamepadEvent::from(RawGamepadButtonChangedEvent::new(stray, B::South, 1.0)));
                out.push(RawGamepadEvent::from(RawGamepadAxisChangedEvent::new(stray, GamepadAxis::LeftStickX, 1.0)));
            }
            t.stray_held = true;
            t.step = step;
            t.wait = 10;
        }
        1 => {
            let live = id.is_some_and(|e| pads.get(e).is_ok());
            let stray_live = t.stray.is_some_and(|e| pads.get(e).is_ok());
            let party = session.state.party.len();
            t.check("a controller that is not the smoke's own is not read (BL-3075)", stray_live && party == 0 && !pad.active, format!("stray pad has Gamepad: {stray_live}, A held on it; party size {party}, pad.active = {}", pad.active));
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
            t.check("prompts switch to controller buttons", pad.active && talk == "A", format!("pad.active = {}; bar: {bar}", pad.active));
            t.check("the pointer is hidden while the controller is in use (BL-3044)", !cursor.visible, format!("pointer visible: {}", cursor.visible));
            crate::flat_check::shoot(&mut commands, t.report.with_file_name("pad-smoke-field.png"));
            t.mark = pos(&s);
            out.push(b(B::DPadUp, 1.0));
            t.since = t.frame;
            t.wait = 1;
        }
        // BL-3132: walking runs on real time, so wait for the walk to begin (capped), not a frame count: 30
        // frames walked the player far further north at a slow frame rate than at a fast one.
        4 if pos(&s) == t.mark && t.frame - t.since < 600 => {
            t.step = step;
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
            t.check("a key the controller is also pressing keeps controller prompts", pad.active && talk == "A", format!("pad.active = {}; bar: {bar}", pad.active));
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
        // BL-3132: wait for the switch itself (capped at 5 s of real time), not a fixed 0.15 s: the bar is rebuilt
        // on a later frame, and at 12 frames a second 0.15 s is under two frames.
        9 if (pad.active || talk != "Space") && time.elapsed_secs() - t.mark_f < 5. => {
            t.step = step;
        }
        9 => {
            t.check("keyboard use switches prompts back to keys", !pad.active && talk == "Space", format!("pad.active = {}; bar: {bar}", pad.active));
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
            // BL-3132: south, the way the player came (always open), and until the walk begins (capped): north
            // depended on how far the earlier steps had walked, which a slow frame rate made reach the town's
            // north edge (seen: stuck at row 2 at 12 frames a second).
            t.mark = pos(&s);
            out.push(a(GamepadAxis::LeftStickY, -1.0));
            t.since = t.frame;
            t.wait = 1;
        }
        13 if pos(&s) == t.mark && t.frame - t.since < 600 => {
            t.step = step;
        }
        13 => {
            out.push(a(GamepadAxis::LeftStickY, 0.0));
            t.wait = 30;
        }
        14 => {
            let now = pos(&s);
            let stuck = keys.pressed(up) || keys.pressed(KeyCode::ArrowDown);
            t.check("left stick walks", now != t.mark && !stuck, format!("before [{}] after [{now}]; ArrowUp or ArrowDown still held: {stuck}", t.mark));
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
            crate::flat_check::shoot_screen(&mut commands, t.report.with_file_name("pad-smoke-start-menu.png"));
            t.mark = "down-released".into();
            t.wait = 3;
            // BL-3244: first the POKeMON screen's row of choices (steps 170 to 180), then back to the walk down to SAVE.
            t.step = 168;
        }
        // The team screen's SUMMARY and ITEM are drawn in one row: the d-pad's right and left walk it, up and
        // down do nothing there. Each press is a release in one frame and a press in a later one (BL-3139).
        168 => {
            out.push(b(B::DPadDown, 1.0));
            t.wait = 4;
        }
        169 => {
            out.push(b(B::DPadDown, 0.0));
            t.wait = 12;
        }
        170 => {
            t.check("the start menu stands on POKeMON for the team row", entry == Some(super::start_menu::Entry::Pokemon), format!("{entry:?}"));
            out.push(b(B::South, 1.0));
            t.wait = 4;
        }
        171 => {
            out.push(b(B::South, 0.0));
            t.wait = 15;
        }
        172 => {
            out.push(b(B::South, 1.0));
            t.wait = 4;
        }
        173 => {
            out.push(b(B::South, 0.0));
            t.wait = 15;
        }
        174 | 176 | 178 | 180 => {
            use super::team_screen::Mode as M;
            let (want, button) = match step {
                174 => (M::Actions(0), B::DPadRight),
                176 => (M::Actions(1), B::DPadLeft),
                178 => (M::Actions(0), B::DPadDown),
                _ => (M::Actions(0), B::East),
            };
            let what = match step {
                174 => "A twice on the start menu's POKeMON opens the choices on SUMMARY",
                176 => "d-pad right on the team's row of choices moves to ITEM",
                178 => "d-pad left moves back to SUMMARY",
                _ => "d-pad down does nothing on a row of choices",
            };
            t.check(what, team.open && team.mode == want, format!("open {}, mode {:?}", team.open, team.mode));
            if step == 176 {
                // The row with ITEM highlighted after one RIGHT.
                crate::flat_check::shoot_screen(&mut commands, t.report.with_file_name("pad-smoke-team-row.png"));
            }
            out.push(b(button, 1.0));
            t.wait = 4;
        }
        // SELECT (View, a tap) on the cards picks the highlighted card up; B puts it back (the team's SWITCH, FireRed's party menu).
        182 => {
            t.check("B on the row of choices goes back to the team's cards", team.open && team.mode == super::team_screen::Mode::List, format!("open {}, mode {:?}", team.open, team.mode));
            t.check("the row of choices has no SWITCH, CANCEL or NICKNAME", !team.list().iter().any(|a| matches!(a.label(), "SWITCH" | "CANCEL" | "NICKNAME")), format!("{:?}", team.list().iter().map(|a| a.label()).collect::<Vec<_>>()));
            out.push(b(B::Select, 1.0));
            t.wait = 4;
        }
        183 => {
            out.push(b(B::Select, 0.0));
            t.wait = 15;
        }
        184 => {
            t.check("View (SELECT) on the cards picks the highlighted card up", team.open && team.mode == super::team_screen::Mode::List && team.picked == Some(team.cursor), format!("open {}, mode {:?}, picked {:?}, cursor {}", team.open, team.mode, team.picked, team.cursor));
            out.push(b(B::East, 1.0));
            t.wait = 4;
            t.step = 191;
        }
        191 => {
            out.push(b(B::East, 0.0));
            t.wait = 15;
        }
        192 => {
            t.check("B puts the picked-up card back and the cards stay open", team.open && team.mode == super::team_screen::Mode::List && team.picked.is_none(), format!("open {}, mode {:?}, picked {:?}", team.open, team.mode, team.picked));
            // NICKNAME has its own button, RT, on the cards: it opens the name entry.
            out.push(b(B::RightTrigger2, 1.0));
            t.wait = 4;
            t.step = 187;
        }
        187 => {
            out.push(b(B::RightTrigger2, 0.0));
            t.wait = 15;
        }
        188 => {
            t.check("RT on the cards opens the name entry (NICKNAME)", team.open && team.naming(), format!("open {}, mode {:?}", team.open, team.mode));
            out.push(b(B::Start, 1.0));
            t.wait = 4;
        }
        189 => {
            out.push(b(B::Start, 0.0));
            t.wait = 15;
        }
        190 => {
            t.check("OK on the name entry goes back to the cards", team.open && team.mode == super::team_screen::Mode::List, format!("open {}, mode {:?}", team.open, team.mode));
            out.push(b(B::East, 1.0));
            t.wait = 4;
            t.step = 185;
        }
        185 => {
            out.push(b(B::East, 0.0));
            t.wait = 15;
        }
        186 => {
            t.check("B on the cards closes the team and the start menu comes back", !team.open && menu.open, format!("team {}, start menu {}", team.open, menu.open));
            t.step = 18;
        }
        175 | 177 | 179 | 181 => {
            let button = match step {
                175 => B::DPadRight,
                177 => B::DPadLeft,
                179 => B::DPadDown,
                _ => B::East,
            };
            out.push(b(button, 0.0));
            t.wait = 12;
        }
        // Down until SAVE, past whatever entries come before it (BAG, RED), one entry at a time. BL-3132: Down is held only
        // until the cursor moves (capped), then released: the menu repeats a held key by real seconds (menu_repeat.rs),
        // so a hold of a fixed 20 frames ran past SAVE at a slow frame rate.
        18 if t.mark == "down-released" && entry != Some(super::start_menu::Entry::Save) => {
            out.push(b(B::DPadDown, 1.0));
            t.mark = format!("down-pressed {entry:?}");
            t.since = t.frame;
            t.step = step;
            t.wait = 1;
        }
        18 if t.mark.starts_with("down-pressed") && t.mark == format!("down-pressed {entry:?}") && t.frame - t.since < 600 => {
            t.step = step;
        }
        18 if t.mark.starts_with("down-pressed") => {
            out.push(b(B::DPadDown, 0.0));
            t.mark = "down-released".into();
            t.step = step;
            t.wait = 3;
        }
        // On SAVE (BL-2977): A asks the question; Menu there goes back to the menu and saves nothing.
        18 => {
            t.mark.clear();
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
            t.check("A on OPTION opens OPTION on GAME", p.menu && !menu.open && option.shown.group == 0, format!("option {} start menu {} group {}", p.menu, menu.open, option.shown.group));
            out.push(b(B::RightTrigger, 1.0));
            t.wait = 3;
        }
        // On RULES' first row after RB: the EXP. SHARE row with the controller alone (D-297 BL-3114): up wraps to the
        // group's last row; right flips it and the preset row turns CUSTOM; right again (as often as the row has values) puts both back.
        // BL-3139: each press is a release in one frame and a press in a later one (a release and a press in the same
        // frame is no new press), and each check waits on the row's value, capped at 5 s of real time (BL-3132).
        22 => {
            let rules = session.state.rules();
            let preset = format!("{:?}", rules.preset());
            let mut waiting = false;
            match t.mark_n {
                0 => {
                    out.push(b(B::RightTrigger, 0.0));
                    out.push(b(B::DPadUp, 1.0));
                }
                1 => {
                    out.push(b(B::DPadUp, 0.0));
                    // The group's last row, whichever it is (a row added to RULES must not break this run: BL-3207):
                    // one step down from it wraps back to a row above it.
                    let row = super::option_screen::at(pad.row);
                    let last = super::option_screen::step(pad.row, 1) < pad.row;
                    t.check("up from RULES' first row wraps to the group's last row", last, format!("row {} ({})", pad.row, row.label));
                    // What the rules are before the row is flipped (the row's own value is one of them).
                    t.mark = format!("{rules:?} {preset}");
                    out.push(b(B::DPadRight, 1.0));
                }
                2 => {
                    out.push(b(B::DPadRight, 0.0));
                    t.mark_f = time.elapsed_secs();
                }
                3 => {
                    // Step 3 waits for the rules to differ from what they were.
                    let now = format!("{rules:?} {preset}");
                    let flipped = now != t.mark;
                    if !flipped && time.elapsed_secs() - t.mark_f < 5. {
                        waiting = true;
                    } else {
                        t.check("right flips the last row and the preset shows CUSTOM", flipped && preset == "Custom", format!("{} -> {now}", t.mark));
                        t.presses = 1;
                        t.pressed_from = now;
                        out.push(b(B::DPadRight, 1.0));
                    }
                }
                5 => {
                    // Right again until the rules are what they were: the last row can have more than two values (TEXT SPEED has four, and
                    // came round only after four presses), so each press waits on the row's change (capped at 5 s) and the next one follows,
                    // at most 8.
                    let now = format!("{rules:?} {preset}");
                    if now == t.mark {
                        t.check("right again puts the row and the preset back", true, format!("{} -> {now} after {} presses of right in all", t.mark, t.presses + 1));
                    } else if now == t.pressed_from && time.elapsed_secs() - t.mark_f < 5. {
                        waiting = true;
                    } else if now != t.pressed_from && t.presses < 8 {
                        t.presses += 1;
                        t.pressed_from = now;
                        out.push(b(B::DPadRight, 1.0));
                        // Back to the release (4), then here again.
                        t.mark_n = 3;
                    } else {
                        t.check("right again puts the row and the preset back", false, format!("{} -> {now} after {} presses of right in all", t.mark, t.presses + 1));
                    }
                }
                _ => {
                    out.push(b(B::DPadRight, 0.0));
                    t.mark_f = time.elapsed_secs();
                }
            }
            if waiting {
                t.step = 22;
            } else if t.mark_n < 5 {
                t.mark_n += 1;
                t.step = 22;
            } else {
                t.mark_n = 0;
            }
            t.wait = if waiting { 0 } else { 3 };
        }
        23 => {
            out.push(b(B::RightTrigger, 1.0));
            t.wait = 3;
        }
        // RB until CONTROLS (RULES and DISPLAY come before it).
        24 if super::option_screen::GROUPS[option.shown.group].0 != "CONTROLS" && t.frame < 20_000 => {
            out.push(b(B::RightTrigger, 0.0));
            t.step = 23;
            t.wait = 3;
        }
        24 => {
            out.push(b(B::RightTrigger, 0.0));
            let row = super::option_screen::at(pad.row);
            t.check("RB to CONTROLS, on its first row", super::option_screen::GROUPS[option.shown.group].0 == "CONTROLS" && row.key == KeyCode::Digit3, format!("group {}, row {} ({})", option.shown.group, pad.row, row.label));
            let sh = &option.shown;
            let named = sh.prompts.iter().any(|(g, a)| g == "A" && a == "CHANGE") && !sh.prompts.iter().any(|(g, _)| g.contains("Tab"));
            let first = sh.rows.first().is_some_and(|r| r.0 == "CAMERA WITH THE MOUSE OR STICK" && r.2);
            t.check("OPTION shows the highlighted row, its help line and controller buttons", first && named && !sh.help.is_empty() && !hud.contains("SETTINGS"), format!("{sh:?}"));
            crate::flat_check::shoot_screen(&mut commands, t.report.with_file_name("pad-smoke-settings.png"));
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
            // BL-3113 (D-296): the practice battle is the save's own first Pokemon against the rival FireRed pairs with it.
            let own = session.state.party.iter().find(|m| m.hp != 0).map(|m| super::team_screen::species_name(&session.data, m.species).to_uppercase());
            let rival = firered_native_prototype::starter::rival_trainer(&session.data, &session.state)
                .and_then(|n| session.data.trainer(n)).map(|t| super::team_screen::species_name(&session.data, t.party[0].0).to_uppercase());
            let shown = [battle.battle.mons[0].species.to_uppercase(), battle.battle.mons[1].species.to_uppercase()];
            t.check("Y's rival battle is the team's own Pokemon against its rival", own.as_deref() == Some(shown[0].as_str()) && rival.as_deref() == Some(shown[1].as_str()), format!("{shown:?} (team {own:?}, rival {rival:?})"));
            t.check("held button does not leak into the battle", turn == t.mark_n, format!("turn {} -> {turn} while Y stayed held", t.mark_n));
            let ok = labels.iter().any(|l| l.starts_with("A  ")) && labels.iter().any(|l| l == "View  RETURN") && !labels.iter().any(|l| l == "Esc  RETURN");
            t.check("battle buttons name controller buttons", ok, format!("labels: {labels:?}"));
            crate::flat_check::shoot(&mut commands, t.report.with_file_name("pad-smoke-battle.png"));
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
            let ok = labels.iter().any(|l| l == "Esc  RETURN") && labels.iter().any(|l| l.starts_with("1  ")) && !labels.iter().any(|l| l == "View  RETURN");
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
            let ok = labels.iter().any(|l| l == "View  RETURN") && labels.iter().any(|l| l.starts_with("A  "));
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
            // Exploring again: LT is F1, which hides the text box.
            out.push(b(B::LeftTrigger2, 1.0));
            t.wait = 3;
        }
        44 => {
            out.push(b(B::LeftTrigger2, 0.0));
            t.wait = 5;
        }
        45 => {
            t.check("LT hides the place chip and the prompt bar while exploring", p.hud_hidden && !bar_shown, format!("hud_hidden = {}, bar shown = {bar_shown}", p.hud_hidden));
            out.push(b(B::LeftTrigger2, 1.0));
            t.wait = 3;
        }
        46 => {
            out.push(b(B::LeftTrigger2, 0.0));
            t.wait = 5;
        }
        47 => {
            t.check("LT shows the chip and the bar again", !p.hud_hidden && bar_shown, format!("hud_hidden = {}, bar shown = {bar_shown}", p.hud_hidden));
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
                t.check(name, now != t.mark && bar_shown && !p.hud_hidden, format!("fullscreen {} -> {now} after {held_for:.2}s; bar shown = {bar_shown}", t.mark));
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
            if !(pad.shows_pad() && talk == "A") {
                t.bad += 1;
                if t.first_bad.is_empty() {
                    t.first_bad = bar.clone();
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
        // SU-1, SU-3: the POKéMON screen's summary with the controller alone. Menu opens the start menu, up to POKéMON, A;
        // A on a card, A on SUMMARY; then RB and LB turn the tabs, A on MOVES opens MOVE MEMORY's small menu, B walks back.
        58 => {
            t.mark.clear();
            t.mark_n = 0;
            out.push(b(B::Start, 1.0));
            t.wait = 3;
        }
        59 => {
            out.push(b(B::Start, 0.0));
            t.wait = 10;
        }
        60 if entry != Some(super::start_menu::Entry::Pokemon) && t.mark_n < 12 => {
            t.mark_n += 1;
            out.push(b(B::DPadUp, 1.0));
            t.step = 61;
            t.wait = 3;
        }
        60 => {
            t.mark_n = 0;
            out.push(b(B::South, 1.0));
            t.step = 62;
            t.wait = 3;
        }
        61 => {
            out.push(b(B::DPadUp, 0.0));
            t.step = 60;
            t.wait = 3;
        }
        62 => {
            out.push(b(B::South, 0.0));
            t.wait = 20;
        }
        63 => match t.mark.as_str() {
            "" => {
                t.check("A on POKéMON in the start menu opens the POKéMON screen", team.open && !menu.open, format!("team {}, start menu {}", team.open, menu.open));
                // Y on the POKéMON screen, from the start menu, opens the BOXES (the hint reads "Y BOXES"; BL-3011). What the conditions of
                // team_screen.rs's BOXES line are is logged with the check, so a failure says which one.
                t.step = 63;
                out.push(b(B::North, 1.0));
                t.mark = "y".into();
                t.wait = 3;
            }
            "y" => {
                t.step = 63;
                out.push(b(B::North, 0.0));
                t.mark = "after".into();
                t.wait = 12;
            }
            "after" => {
                let rules = session.state.rules();
                let bar: Vec<String> = team_shown.shown.prompts.iter().map(|(g, a)| format!("{g} {a}")).collect();
                t.check(
                    "Y on the POKéMON screen opens the BOXES",
                    boxes.open,
                    format!(
                        "boxes open {}; team open {}, mode {:?}, picked {:?}, order {}, boxes_from_menu {}; pad.held {:?}; bar {bar:?}",
                        boxes.open, team.open, team.mode, team.picked, team.order, rules.boxes_from_menu, pad.held
                    ),
                );
                t.step = 63;
                if boxes.open {
                    // B leaves the BOXES: the POKéMON screen is back for the walk that follows.
                    out.push(b(B::East, 1.0));
                    t.mark = "back".into();
                    t.wait = 3;
                } else {
                    t.mark = "done".into();
                }
            }
            "back" => {
                t.step = 63;
                out.push(b(B::East, 0.0));
                t.mark = "back2".into();
                t.wait = 12;
            }
            "back2" => {
                t.check("B closes the BOXES and the POKéMON screen is back", !boxes.open && team.open && team.mode == super::team_screen::Mode::List, format!("boxes {}, team {}, mode {:?}", boxes.open, team.open, team.mode));
                t.mark.clear();
            }
            _ => {
                t.mark.clear();
            }
        },
        // One button at a time: pressed, released a few frames later, then the screen's state checked (BL-3139: never two
        // changes of one button in a frame).
        64 if t.mark_n < SUMMARY_WALK.len() => {
            let (button, expect, name) = SUMMARY_WALK[t.mark_n];
            t.step = 64;
            match t.mark.as_str() {
                "" => {
                    // The rule goes off just before the A that must do nothing (the rows of RULES are checked above).
                    if t.mark_n == 15 {
                        let mut r = session.state.rules();
                        r.remember_moves = false;
                        session.state.rules = Some(r);
                        t.wait = 12;
                        t.mark = "off".into();
                    } else {
                        out.push(b(button, 1.0));
                        t.mark = "held".into();
                        t.wait = 3;
                    }
                }
                "off" => {
                    out.push(b(button, 1.0));
                    t.mark = "held".into();
                    t.wait = 3;
                }
                "held" => {
                    out.push(b(button, 0.0));
                    t.mark = "released".into();
                    t.wait = 12;
                }
                _ => {
                    let now = format!("{:?}", team.mode);
                    let known = session.state.party.get(team.cursor).map_or(0, |m| m.moves.iter().filter(|x| **x != 0).count());
                    let bar_has_a = team_shown.shown.prompts.iter().any(|(_, a)| a == "MOVE MEMORY");
                    // What each step must also show: the highlight moved, the move is gone, no A prompt with the rule off.
                    let more = match t.mark_n {
                        8 => team.move_cursor == 1,
                        12 => {
                            t.mark_f = known as f32;
                            known >= 2
                        }
                        13 => known as f32 + 1. == t.mark_f && session.state.party.get(team.cursor).is_some_and(|m| !m.forgotten.is_empty()),
                        15 => !bar_has_a,
                        _ => true,
                    };
                    t.check(name, now == expect && team.open && more, format!("{button:?}: expected {expect}, the screen is on {now}; {known} moves, highlight {}, A prompt shown {bar_has_a}", team.move_cursor));
                    if t.mark_n == 15 {
                        let mut r = session.state.rules();
                        r.remember_moves = true;
                        session.state.rules = Some(r);
                    }
                    if t.mark_n == 5 {
                        let bar: Vec<String> = team_shown.shown.prompts.iter().map(|(g, a)| format!("{g} {a}")).collect();
                        t.check("the controller's summary bar names LB / RB and the A prompt, no keyboard key", bar.iter().any(|p| p.starts_with("LB / RB")) && bar.iter().any(|p| p.ends_with("MOVE MEMORY")) && !bar.iter().any(|p| !keyboard_keys_named(p).is_empty()), format!("{bar:?}"));
                    }
                    t.mark.clear();
                    t.mark_n += 1;
                    t.wait = 2;
                }
            }
        }
        64 => {}
        65 => {
            out.push(b(B::East, 1.0));
            t.wait = 3;
        }
        66 => {
            out.push(b(B::East, 0.0));
            t.wait = 10;
        }
        67 => {
            t.check("B closes the POKéMON screen and the start menu comes back", !team.open && menu.open, format!("team {}, start menu {}", team.open, menu.open));
            out.push(b(B::East, 1.0));
            t.wait = 3;
        }
        68 => {
            out.push(b(B::East, 0.0));
            t.wait = 10;
        }
        69 => {
            t.check("B closes the start menu again", !menu.open, format!("start menu open = {}", menu.open));
            t.wait = 5;
        }
        // The owner's way (receipts 2026-12-06: Y does not open the BOXES on his controller): the POKeMON screen opened from the field by X
        // (West, the "X TEAM" hint, not from the start menu), then Y as a real tap of about 8 frames, through the same raw gamepad events.
        70 => match t.mark.as_str() {
            "" => {
                t.step = 70;
                out.push(b(B::West, 1.0));
                t.mark = "w".into();
                t.wait = 3;
            }
            "w" => {
                t.step = 70;
                out.push(b(B::West, 0.0));
                t.mark = "open".into();
                t.wait = 40;
            }
            "open" => {
                t.step = 70;
                t.check("X on the field opens the POKéMON screen", team.open && !menu.open, format!("team {}, start menu {}, mode {:?}", team.open, menu.open, team.mode));
                out.push(b(B::North, 1.0));
                t.mark = "y".into();
                t.wait = 8;
            }
            "y" => {
                t.step = 70;
                out.push(b(B::North, 0.0));
                t.mark = "after".into();
                t.wait = 12;
            }
            "after" => {
                t.step = 70;
                let bar: Vec<String> = team_shown.shown.prompts.iter().map(|(g, a)| format!("{g} {a}")).collect();
                t.check(
                    "Y on the POKéMON screen opened from the field opens the BOXES",
                    boxes.open,
                    format!("boxes open {}; team open {}, mode {:?}, picked {:?}, order {}; pad.held {:?}; bar {bar:?}", boxes.open, team.open, team.mode, team.picked, team.order, pad.held),
                );
                t.mark = "close".into();
            }
            m if m.starts_with("close") => {
                // B up to six times: the BOXES, then the POKéMON screen (a bounded loop: a stuck screen must not hang the run).
                t.step = 70;
                let n: u32 = m[5..].trim_start_matches('_').trim_start_matches("up").parse().unwrap_or(0);
                if m.starts_with("close_up") {
                    out.push(b(B::East, 0.0));
                    t.mark = format!("close{}", n + 1);
                    t.wait = 15;
                } else if (boxes.open || team.open) && n < 6 {
                    out.push(b(B::East, 1.0));
                    t.mark = format!("close_up{n}");
                    t.wait = 3;
                } else {
                    t.mark = "end".into();
                }
            }
            _ => {
                t.mark.clear();
            }
        },
        71 => {
            out.push(RawGamepadEvent::Connection(GamepadConnectionEvent::new(e, GamepadConnection::Disconnected)));
            t.wait = 10;
        }
        _ => {
            let stuck: Vec<String> = keys.get_pressed().map(|k| format!("{k:?}")).collect();
            let gone = t.pad.is_some_and(|e| pads.get(e).is_err());
            t.check("disconnect releases everything", gone && stuck.is_empty(), format!("virtual pad removed: {gone}, other pads connected: {}, keys still down: {stuck:?}", pad.connected));
            t.check("disconnect switches prompts back to keys", !pad.shows_pad() && talk == "Space", format!("shows_pad = {}; bar: {bar}", pad.shows_pad()));
            let named: Vec<String> = t.named.iter().take(8).cloned().collect();
            let screens: Vec<&str> = t.screens.iter().copied().collect();
            t.check(
                "D-50: on controller prompts no shown text names a keyboard key",
                t.named.is_empty() && t.scanned > 100 && t.screens.len() >= 4,
                format!("{} frames scanned on {screens:?}; {} texts named keys: {named:?}", t.scanned, t.named.len()),
            );
            let n = t.checks.len();
            t.check("every expected check ran", n == EXPECTED_CHECKS - 1, format!("{n} checks before this one, expected {}", EXPECTED_CHECKS - 1));
            let passed = t.checks.iter().all(|c| c["passed"] == true);
            let report = serde_json::json!({ "passed": passed, "frames": t.frame, "checks": t.checks });
            let _ = crate::smoke_report::write(&t.report, serde_json::to_string_pretty(&report).unwrap());
            w.6.write(if passed { AppExit::Success } else { AppExit::error() });
            t.enabled = false;
            if !passed {
                // main() drops App::run()'s exit code, so fail the process explicitly for build.ps1.
                firered_native_prototype::log_out::exit(1);
            }
        }
    }
    // BL-3139: a frame that changes one button twice fails the run (a check recorded only then, so the count is off too).
    if let Some(button) = same_button_twice(&out) {
        t.check("no frame changes one button twice", false, format!("step {step}: {button:?} twice in one frame"));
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
    /// BL-3139: step 22 released and pressed right in one frame, so the EXP. SHARE row never flipped back. A frame that
    /// changes one button twice is refused; one change per button per frame passes.
    #[test]
    fn one_frame_never_changes_one_button_twice() {
        use bevy::input::gamepad::{RawGamepadButtonChangedEvent, RawGamepadEvent};
        let b = |button: GamepadButton, v: f32| RawGamepadEvent::from(RawGamepadButtonChangedEvent::new(Entity::PLACEHOLDER, button, v));
        assert_eq!(super::same_button_twice(&[b(GamepadButton::DPadRight, 0.0), b(GamepadButton::DPadRight, 1.0)]), Some(GamepadButton::DPadRight));
        assert_eq!(super::same_button_twice(&[b(GamepadButton::DPadUp, 0.0), b(GamepadButton::DPadRight, 1.0)]), None);
        assert_eq!(super::same_button_twice(&[b(GamepadButton::RightTrigger, 0.0), b(GamepadButton::DPadUp, 1.0)]), None);
    }

    /// RP-1: both sticks held in for a second report a problem, once per hold.
    #[test]
    fn both_sticks_for_a_second_report_a_problem_once() {
        let (mut since, mut fired) = (None, false);
        assert!(!report_hold(&mut since, &mut fired, true, 10.0), "not at once");
        assert!(!report_hold(&mut since, &mut fired, true, 10.5));
        assert!(report_hold(&mut since, &mut fired, true, 11.0), "after a second");
        assert!(!report_hold(&mut since, &mut fired, true, 12.5), "once per hold");
        assert!(!report_hold(&mut since, &mut fired, false, 12.6));
        assert!(!report_hold(&mut since, &mut fired, true, 13.0));
        assert!(report_hold(&mut since, &mut fired, true, 14.0), "a new hold reports again");
    }

    use super::*;
    use GamepadButton as B;

    /// BL-3075: no controller in a run that ignores them; only the smoke's own in the controller smoke
    /// (none before it exists); every controller in a player's run.
    #[test]
    fn the_controller_smoke_reads_only_its_own_controller() {
        let mut world = World::new();
        let (own, other) = (world.spawn_empty().id(), world.spawn_empty().id());
        assert!(pad_is_read(own, false, false, None) && pad_is_read(other, false, false, None), "a player's run");
        assert!(!pad_is_read(own, true, false, None) && !pad_is_read(own, true, true, Some(own)), "ignored");
        assert!(pad_is_read(own, false, true, Some(own)) && !pad_is_read(other, false, true, Some(own)), "the smoke");
        assert!(!pad_is_read(other, false, true, None), "before the smoke's controller exists");
    }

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
        // The boxes (BL-3259): B is back, not A; LB and RB change the box.
        assert_eq!(map(Ctx::Menu, B::LeftTrigger2), [K::F1], "LT: HELP over the OPTION panel");
        assert_eq!(map(Ctx::Welcome, B::LeftTrigger2), [K::F1], "LT: HELP over the welcome's naming screen");
        assert_eq!(map(Ctx::Boxes, B::South), [K::Space]);
        assert_eq!(map(Ctx::Boxes, B::East), [K::ShiftLeft]);
        assert_eq!(map(Ctx::Boxes, B::LeftTrigger), [K::KeyQ]);
        assert_eq!(map(Ctx::Boxes, B::RightTrigger), [K::KeyE]);
        // A script's POKeMON screen (its chooser: the Day Care's, a trade's, the move tutor's, any "choose a POKeMON"): A chooses, B
        // cancels and is never A's Space, Y is the BOXES key (a trade's chooser opens them where the rules have them), LB and RB step
        // through the team, the D-pad moves; nothing of the field's (no X to close, no camera, no text box, no NICKNAME).
        assert_eq!(map(Ctx::Chooser, B::South), [K::Space]);
        assert_eq!(map(Ctx::Chooser, B::East), [K::ShiftLeft]);
        assert_eq!(map(Ctx::Chooser, B::North), [K::KeyX]);
        assert_eq!(map(Ctx::Chooser, B::LeftTrigger), [K::KeyQ]);
        assert_eq!(map(Ctx::Chooser, B::RightTrigger), [K::KeyE]);
        assert_eq!(map(Ctx::Chooser, B::DPadDown), [K::ArrowDown]);
        assert_eq!(keys_for(Ctx::Chooser, Source::Stick(Dir::Up), true, &mut 0), [K::ArrowUp]);
        assert!([B::West, B::RightThumb, B::RightTrigger2, B::Select].iter().all(|b| map(Ctx::Chooser, *b).is_empty()), "no field button on a script's chooser");
        assert_eq!(map(Ctx::Chooser, B::LeftTrigger2), [K::F1], "LT: HELP over a script's chooser and name entry");
        assert_eq!(map(Ctx::Field, B::South), [K::Space]);
        assert_eq!(map(Ctx::Field, B::East), [K::ShiftLeft]);
        // Y: the practice battle (when on) and BOXES on the POKeMON screen (BL-3011).
        assert_eq!(map(Ctx::Field, B::North), [K::KeyB, K::KeyX]);
        assert_eq!(keys_for(Ctx::Field, Source::Button(B::North), false, &mut 0), [K::KeyX]);
        assert_eq!(map(Ctx::Field, B::LeftTrigger), [K::KeyQ]);
        assert_eq!(map(Ctx::Field, B::RightTrigger), [K::KeyE]);
        assert_eq!(map(Ctx::Field, B::RightThumb), [K::KeyR]);
        // RT is NICKNAME on the POKéMON screen's list (Y stays BOXES, X closes).
        assert_eq!(map(Ctx::Field, B::RightTrigger2), [crate::team_screen::NICKNAME_KEY]);
        assert_eq!(map(Ctx::Field, B::LeftTrigger2), [K::F1], "LT hides the text box; SELECT is View's tap");
        assert_eq!(map(Ctx::Field, B::West), [K::KeyT]);
        assert_eq!(map(Ctx::Field, B::DPadLeft), [K::ArrowLeft]);
        assert_eq!(keys_for(Ctx::Field, Source::Stick(Dir::Down), true, &mut 0), [K::ArrowDown]);
        assert_eq!(map(Ctx::Starter, B::West), [K::Digit1]);
        assert_eq!(map(Ctx::Starter, B::North), [K::Digit2]);
        assert_eq!(map(Ctx::Starter, B::East), [K::Digit3]);
        assert_eq!(map(Ctx::Starter, B::South), [K::Space]);
        assert_eq!(map(Ctx::Dialogue, B::South), [K::Space]);
        assert_eq!(map(Ctx::Dialogue, B::East), [K::Space]);
        let yes_no = Ctx::List { back: true, direct: true };
        assert_eq!(map(yes_no, B::South), [K::Space]);
        assert_eq!(map(yes_no, B::East), [K::Backspace]);
        assert_eq!(map(yes_no, B::West), [K::Digit2]);
        // The battle's YES/NO: A answers the lit one (Space), B is NO, the D-pad moves the cursor; never A = the key 1 (YES).
        assert_eq!(map(Ctx::BattleAsk, B::South), [K::Space]);
        assert_eq!(map(Ctx::BattleAsk, B::East), [K::ShiftLeft]);
        assert_eq!(map(Ctx::BattleAsk, B::DPadLeft), [K::ArrowLeft]);
        // Every other question (save, return to title, the PC's counts, a script's YES/NO list, the nickname, a shop's amount):
        // A is Space, the lit answer, never the key 1 that means YES whatever the cursor says.
        for ctx in [Ctx::SaveQuestion, Ctx::Dialogue, Ctx::List { back: true, direct: true }, Ctx::List { back: true, direct: false }, Ctx::List { back: false, direct: false }, Ctx::List { back: false, direct: true }] {
            let a_keys = map(ctx, B::South);
            assert!(a_keys.contains(&K::Space) && !a_keys.contains(&K::Digit1), "A in {ctx:?} answers the lit one: {a_keys:?}");
        }
        let fight = Ctx::Battle { over: false };
        assert_eq!(map(fight, B::South), [K::Digit1]);
        assert_eq!(map(fight, B::East), [K::Digit2]);
        assert_eq!(map(fight, B::West), [K::Digit3]);
        assert_eq!(map(fight, B::North), [K::Digit4]);
        // The owner's choice for 0.8.0: in battle LB runs and RB throws a POKé BALL.
        assert_eq!(map(fight, B::RightTrigger), [K::KeyC]);
        assert_eq!(map(fight, B::LeftTrigger), [K::Digit5]);
        assert_eq!((BATTLE_BALL_BUTTON, BATTLE_RUN_BUTTON), (B::RightTrigger, B::LeftTrigger));
        // The README's Controls table says what the binding does (one row per action, controller column last).
        let row = include_str!("../../README.md").lines().find(|l| l.starts_with("| Throw a Poké Ball / Run away |")).expect("README Controls row");
        let want = format!("| {} / {} |", button_name(Style::Xbox, BATTLE_BALL_BUTTON), button_name(Style::Xbox, BATTLE_RUN_BUTTON));
        assert!(row.ends_with(&want), "README says {row:?}, the binding {want:?}");
        assert_eq!(map(fight, B::RightThumb), [K::KeyR]);
        assert_eq!(map(fight, B::Select), [K::Escape]);
        assert_eq!(map(fight, B::DPadUp), [K::KeyM], "MEGA EVOLUTION");
        // RT opens the team chooser; in it the D-pad moves, A sends out, B goes back (D-42).
        assert_eq!(map(fight, B::RightTrigger2), [K::Digit6]);
        assert_eq!(map(Ctx::BattleTeam, B::South), [K::Space]);
        assert_eq!(map(Ctx::BattleTeam, B::East), [K::ShiftLeft]);
        assert_eq!(map(Ctx::BattleTeam, B::DPadDown), [K::ArrowDown]);
        // Direct buttons (CB-2 to CB-4): in the chooser X, Y, LB, RB, LT, RT are the first to the sixth
        // Pokémon; in "Forget which move?" X, Y, LB, RB highlight a move. A and B are never a choice.
        let direct: Vec<Vec<K>> = CHOICE_BUTTONS.iter().map(|b| map(Ctx::BattleTeam, *b)).collect();
        // LT is the stats button, held with a Pokemon's button (BL-3266): it is I, not the fifth Pokemon's digit.
        assert_eq!(direct, [[K::Digit1], [K::Digit2], [K::Digit3], [K::Digit4], [K::KeyI], [K::Digit6]]);
        assert_eq!(STATS_BUTTON, B::LeftTrigger2);
        // The chooser of a switch (or an item's target): X, Y, LB, RB, RT are the first to the fifth button's Pokemon; LT is stats.
        let send: Vec<Vec<K>> = SEND_BUTTONS.iter().map(|b| map(Ctx::BattleSend, *b)).collect();
        assert_eq!(send, SEND_JUMP.map(|k| vec![k]));
        assert_eq!(map(Ctx::BattleSend, STATS_BUTTON), [K::KeyI]);
        let jump: Vec<Vec<K>> = CHOICE_BUTTONS[..4].iter().map(|b| map(Ctx::BattleLearn, *b)).collect();
        assert_eq!(jump, FORGET_JUMP.map(|k| vec![k]));
        assert_eq!(map(Ctx::BattleLearn, B::South), [K::Space]);
        assert_eq!(map(Ctx::BattleLearn, B::East), [K::ShiftLeft]);
        assert_eq!(map(Ctx::BattleLearn, B::DPadDown), [K::ArrowDown]);
        assert!(map(Ctx::BattleLearn, B::LeftTrigger2).is_empty() && map(Ctx::BattleLearn, B::RightTrigger2).is_empty());
        assert!(!CHOICE_BUTTONS.contains(&B::South) && !CHOICE_BUTTONS.contains(&B::East));
        assert_eq!(CHOICE_BUTTONS.map(|b| button_name(Style::Xbox, b)), ["X", "Y", "LB", "RB", "LT", "RT"]);
        assert_eq!(map(Ctx::Battle { over: true }, B::South), [K::Escape]);
        // A page that waits (OAK's lessons): A and B pass it, and no other button chooses a move behind it.
        assert_eq!((map(Ctx::BattlePage, B::South), map(Ctx::BattlePage, B::East)), (vec![K::Space], vec![K::Space]));
        assert!([B::West, B::North, B::Select, B::RightTrigger2, B::LeftTrigger2].iter().all(|b| map(Ctx::BattlePage, *b).is_empty()));
        assert_eq!(map(Ctx::Menu, B::East), [K::Tab]);
        // Outside battle View is the tap/hold gesture (view_gesture), so it maps to nothing on
        // press; in battle it still leaves the battle (asserted above).
        assert!(map(Ctx::Field, B::Select).is_empty());
        assert!(map(Ctx::Starter, B::Select).is_empty());
        for ctx in [Ctx::Field, Ctx::Starter, Ctx::Dialogue, Ctx::List { back: true, direct: true }, Ctx::List { back: false, direct: false }, fight, Ctx::Menu, Ctx::StartMenu, Ctx::Chooser] {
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
    fn option_cursor_stays_in_its_group_and_a_changes_the_row() {
        use super::super::option_screen::{at, change_group};
        let mut row = 0;
        // Up from GAME's first row wraps to GAME's last.
        keys_for(Ctx::Menu, Source::Button(B::DPadUp), true, &mut row);
        assert_eq!(row, 2);
        assert_eq!(at(row).key, KeyCode::KeyZ, "GAME SPEED, GAME's last row");
        keys_for(Ctx::Menu, Source::Stick(Dir::Down), true, &mut row);
        assert_eq!(row, 0);
        // RB: the next group; A, left and right change the highlighted row.
        assert!(keys_for(Ctx::Menu, Source::Button(B::RightTrigger), true, &mut row).is_empty());
        assert_eq!(row, change_group(0, 1));
        assert_eq!(at(row).key, KeyCode::F13);
        assert_eq!(keys_for(Ctx::Menu, Source::Button(B::South), true, &mut row), [KeyCode::F13]);
        assert_eq!(keys_for(Ctx::Menu, Source::Button(B::DPadRight), true, &mut row), [KeyCode::F13]);
        assert!(keys_for(Ctx::Menu, Source::Button(B::LeftTrigger), true, &mut row).is_empty());
        assert_eq!(row, 0);
    }

    /// D-297 (BL-3114) with a controller alone: from OPTION's first row, RB to RULES, up wraps to its last row (EGG CYCLES), EXP.
    /// SHARE, and left, right and A each change it (F25); one change from a preset shows CUSTOM, a second puts it back.
    #[test]
    fn the_exp_share_row_with_a_controller_alone() {
        use super::super::option_screen::at;
        use firered_native_prototype::core::{Preset, Rules};
        let mut row = 0;
        assert!(keys_for(Ctx::Menu, Source::Button(B::RightTrigger), true, &mut row).is_empty());
        assert_eq!(at(row).key, KeyCode::F13, "RULES' first row");
        // BL-3218: the rows are sorted under BATTLES, CATCHING, TEAM, THE FIELD, SAVING, BREEDING; each row's three buttons give its key.
        keys_for(Ctx::Menu, Source::Button(B::DPadUp), true, &mut row);
        for (label, key) in [("TEXT SPEED", KeyCode::IntlRo), ("EGG CYCLES", KeyCode::Lang5), ("EGG ABILITY", KeyCode::Lang4), ("EGG BALL", KeyCode::Lang3), ("EGG MOVES FROM THE MOTHER", KeyCode::Lang2), ("EGG IVS", KeyCode::Lang1), ("EGG NATURE", KeyCode::F35), ("AUTOSAVE", KeyCode::F17), ("MASTER TRAINERS", KeyCode::F6), ("DAY AND NIGHT", KeyCode::F9), ("WILD POKEMON", KeyCode::IntlYen), ("TRAINERS", KeyCode::KanaMode), ("WILD SIZE AND AURA", KeyCode::F10), ("POISON IN THE FIELD", KeyCode::F28), ("REGIONAL FORMS", KeyCode::F32), ("MOVE MEMORY", KeyCode::F15), ("BOXES FROM THE MENU", KeyCode::F14), ("REPEL: USE ANOTHER", KeyCode::F4), ("NO BAG LIMIT", KeyCode::F3), ("TMS NOT USED UP", KeyCode::F2), ("FREE PREMIER BALL", KeyCode::F31), ("NICKNAME AFTER A CATCH", KeyCode::F30), ("CATCH FORMULA", KeyCode::F27), ("BATTLE CAMERA", KeyCode::NonConvert), ("BATTLE SCENES", KeyCode::Convert), ("BADGE STAT BOOSTS", KeyCode::F7), ("MEGA EVOLUTION", KeyCode::F33), ("ABILITIES", KeyCode::F26), ("EXP. SHARE", KeyCode::F25)] {
            assert_eq!(at(row).label, label);
            let table: serde_json::Value = serde_json::from_str(include_str!("../option-keys.json")).unwrap();
            assert_eq!(table["rows"][label].as_str(), Some(format!("{key:?}").as_str()), "{label}: option-keys.json");
            for button in [B::DPadRight, B::DPadLeft, B::South] {
                let mut r = row;
                assert_eq!(keys_for(Ctx::Menu, Source::Button(button), true, &mut r), [key], "{label} {button:?}");
            }
            keys_for(Ctx::Menu, Source::Button(B::DPadUp), true, &mut row);
        }
        // What F25 does (main.rs): flip the row; from Modern that is Custom, flipped again Modern.
        let mut rules = Rules::modern();
        rules.exp_share = Some(!rules.exp_share());
        assert_eq!(rules.preset(), Preset::Custom);
        rules.exp_share = Some(!rules.exp_share());
        assert_eq!(rules.preset(), Preset::Modern);
    }

    #[test]
    fn view_tap_toggles_the_text_box_and_hold_switches_fullscreen() {
        let (mut since, mut fired) = (None, false);
        // Tap: press, release before the hold time -> F1 once, on release.
        assert_eq!(view_gesture(&mut since, &mut fired, true, true, false, 10.0), None);
        assert_eq!(view_gesture(&mut since, &mut fired, false, true, false, 10.3), None);
        assert_eq!(view_gesture(&mut since, &mut fired, false, false, false, 10.4), Some(crate::team_screen::SELECT_KEY));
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
        // MG-4: the D-pad's up is the MEGA EVOLUTION button (M) while a battle waits for a choice; a stick's up is not it.
        assert_eq!(keys_for(Ctx::Battle { over: false }, Source::Button(BATTLE_MEGA_BUTTON), false, &mut cursor), [KeyCode::KeyM]);
        assert!(keys_for(Ctx::Battle { over: false }, Source::Stick(Dir::Up), false, &mut cursor).is_empty());
        assert!(keys_for(Ctx::Battle { over: true }, Source::Button(BATTLE_MEGA_BUTTON), false, &mut cursor).is_empty());
        // A saved game speed is ignored and dropped on the next save (D-24).
        let dir = firered_native_prototype::TestPath::new(format!("fr3d-speed-{}", firered_native_prototype::test_run_id()));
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
    fn keyboard_keys_in_shown_text_are_found() {
        assert_eq!(keyboard_keys_named("Q / E"), ["E", "Q"]);
        assert_eq!(keyboard_keys_named("Space / Enter"), ["Enter", "Space"]);
        assert_eq!(keyboard_keys_named("1  TACKLE  PP 35"), ["1"]);
        assert_eq!(keyboard_keys_named("Take it?\n\n1: Yes   2: No"), ["1", "2"]);
        assert_eq!(keyboard_keys_named("WASD: Move   Shift: Run"), ["Shift", "WASD"]);
        assert_eq!(keyboard_keys_named("1-6, or arrows + Space: Send in"), ["Space", "arrows"]);
        assert_eq!(keyboard_keys_named("Press Esc to return"), ["Esc"]);
        for fine in ["North: Route 1. Enter the houses and lab.", "-", "5", "A  TACKLE  PP 35", "LB / RB", "A: Yes    B: No", "D-pad", "SKY  Lv 3  HP 15/15", "HP 21 / 21", "Lv. 2-5", "RED saved the game.", "OFF", "POKéDEX", "X"] {
            assert!(keyboard_keys_named(fine).is_empty(), "{fine}: {:?}", keyboard_keys_named(fine));
        }
    }

    #[test]
    fn prompts_name_the_buttons_the_mapping_uses() {
        let pad = Pad { connected: true, active: true, ..Default::default() };
        assert_eq!(starter_choices(&pad), "Choose your partner:   X  Bulbasaur     Y  Charmander     B  Squirtle");
        // LP-6: A chooses at the cursor; B backs out only where the list lets B answer; a two-row list keeps X as its second row.
        let list = |back, direct, b| keys_for(Ctx::List { back, direct }, Source::Button(b), true, &mut 0);
        assert_eq!(list(true, false, B::East), [KeyCode::Backspace]);
        assert!(list(false, false, B::East).is_empty());
        assert_eq!(list(true, true, B::West), [KeyCode::Digit2]);
        assert!(list(true, false, B::West).is_empty());
        assert_eq!(list(false, false, B::South), [KeyCode::Space]);
        // The D-pad and the stick are the cursor's keys, as on every list.
        assert_eq!(keys_for(Ctx::List { back: true, direct: false }, Source::Button(B::DPadDown), true, &mut 0), [KeyCode::ArrowDown]);
        let ps = Pad { connected: true, active: true, style: Style::PlayStation, ..Default::default() };
        assert_eq!(ps.name(B::South), "Cross");
        assert_eq!(MOVE_BUTTONS.map(|b| button_name(Style::Xbox, b)), ["A", "B", "X", "Y"]);
    }

    /// The owner's find (0.17.3): LT showed the SELECT line. SELECT is View's tap and nothing else; no screen maps LT or RT to its key (N).
    #[test]
    fn no_screen_maps_a_trigger_to_the_select_key() {
        use GamepadButton as B;
        let contexts = [
            Ctx::Menu, Ctx::Battle { over: false }, Ctx::Battle { over: true }, Ctx::BattlePage, Ctx::BattleTeam, Ctx::BattleSend, Ctx::BattleLearn, Ctx::BattleAsk,
            Ctx::SaveQuestion, Ctx::StartMenu, Ctx::Launcher, Ctx::Welcome, Ctx::List { back: true, direct: true }, Ctx::List { back: false, direct: false }, Ctx::Boxes,
            Ctx::Chooser, Ctx::Dialogue, Ctx::Starter, Ctx::Field,
        ];
        for ctx in contexts {
            for button in [B::LeftTrigger, B::LeftTrigger2, B::RightTrigger, B::RightTrigger2] {
                assert!(!keys_for(ctx, Source::Button(button), true, &mut 0).contains(&KeyCode::KeyN), "{ctx:?} {button:?} must not press SELECT's key");
            }
        }
    }
}

//! Local addition (BL-2846): controller support through gilrs (XInput / Windows.Gaming.Input on Windows).
//!
//! Every screen in this prototype reads `ButtonInput<KeyCode>`, so a controller is translated into
//! the same keys, chosen by what is on screen (walking, dialogue, script choice, starter pick,
//! settings, battle). Keyboard and mouse keep working unchanged.
//!
//! A button keeps the keys it pressed until it is released, so a press never leaks into the next
//! screen: holding A while a battle opens does not pick move 1.
use bevy::input::gamepad::{Gamepad, GamepadButton};
use bevy::prelude::*;
use std::collections::{HashMap, HashSet};

use super::{Preferences, Simulation, battle_screen, field_screen, persistence, slice_start};

/// Stick deflection that counts as a direction press, and the lower level that releases it.
const PRESS: f32 = 0.5;
const RELEASE: f32 = 0.35;
/// Right-stick deadzone for camera look.
const LOOK_DEADZONE: f32 = 0.18;

/// Settings rows reachable with the D-pad: the key the settings menu already reads, and its label.
/// The two-press save reset (R) is left keyboard-only on purpose.
pub(super) const MENU_ROWS: [(KeyCode, &str); 20] = [
    (KeyCode::Digit1, "Camera rotation"),
    (KeyCode::Digit2, "Smooth movement"),
    (KeyCode::Digit3, "Third-person camera"),
    (KeyCode::Digit4, "Diagonal grid movement"),
    (KeyCode::Digit5, "Free movement"),
    (KeyCode::Digit6, "Original surface textures"),
    (KeyCode::Digit7, "Music"),
    (KeyCode::Digit8, "Opening rival battle slice"),
    (KeyCode::Digit9, "Native save/load (restart)"),
    (KeyCode::Digit0, "Original field scripts"),
    (KeyCode::KeyV, "Imported Red playable model"),
    (KeyCode::KeyM, "Original actors and map scenes"),
    (KeyCode::KeyA, "Character animations"),
    (KeyCode::KeyT, "Trainer models"),
    (KeyCode::KeyP, "Pokemon models"),
    (KeyCode::KeyL, "Let's Go scenery"),
    (KeyCode::KeyK, "Effects"),
    (KeyCode::KeyY, "Slice quick start"),
    (KeyCode::KeyG, "3D battle stage"),
    (KeyCode::KeyH, "Let's Go shading"),
];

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
    Choice,
    Dialogue,
    Starter,
    Field,
}

#[derive(Resource, Default)]
pub(super) struct Pad {
    /// At least one controller is connected (drives the on-screen controller hints).
    pub connected: bool,
    /// Right-stick look, already deadzoned; zero outside walking.
    pub look: Vec2,
    /// Highlighted settings row (index into MENU_ROWS).
    pub row: usize,
    held: HashMap<(Entity, Source), Vec<KeyCode>>,
    sticks: HashMap<Entity, [bool; 4]>,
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
    let Source::Button(button) = source else {
        // Stick directions behave like the D-pad.
        return dir_keys(ctx, dir_of(source).unwrap(), row);
    };
    if let Some(d) = dir_of(source) {
        return dir_keys(ctx, d, row);
    }
    if button == B::Start {
        return vec![KeyCode::Tab];
    }
    match ctx {
        Ctx::Menu => match button {
            B::South => vec![MENU_ROWS[*row].0],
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
            B::Select => vec![KeyCode::Escape],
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
            B::North if battle_slice => vec![KeyCode::KeyB],
            B::LeftTrigger => vec![KeyCode::KeyQ],
            B::RightTrigger => vec![KeyCode::KeyE],
            B::RightThumb => vec![KeyCode::KeyR],
            _ => vec![],
        },
    }
}

fn dir_keys(ctx: Ctx, d: Dir, row: &mut usize) -> Vec<KeyCode> {
    match ctx {
        Ctx::Menu => {
            let n = MENU_ROWS.len();
            match d {
                Dir::Up => *row = (*row + n - 1) % n,
                Dir::Down => *row = (*row + 1) % n,
                _ => {}
            }
            vec![]
        }
        Ctx::Battle { .. } => vec![],
        _ => vec![arrow(d)],
    }
}

fn context(
    p: &Preferences,
    s: &Simulation,
    battle: &battle_screen::Screen,
    field: &field_screen::Field,
    session: &persistence::Session,
) -> Ctx {
    if p.menu {
        Ctx::Menu
    } else if battle.active {
        Ctx::Battle { over: battle.battle.winner.is_some() }
    } else if field.active() && field.wants_choice() {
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
pub(super) fn translate(
    pads: Query<(Entity, &Gamepad)>,
    mut keys: ResMut<ButtonInput<KeyCode>>,
    mut pad: ResMut<Pad>,
    p: Res<Preferences>,
    s: Res<Simulation>,
    battle: Res<battle_screen::Screen>,
    field: Res<field_screen::Field>,
    session: Res<persistence::Session>,
) {
    let pad = &mut *pad;
    pad.connected = !pads.is_empty();
    let ctx = context(&p, &s, &battle, &field, &session);

    let mut down: HashSet<(Entity, Source)> = HashSet::new();
    let mut look = Vec2::ZERO;
    for (entity, gamepad) in &pads {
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
        }
    }
    pad.sticks.retain(|e, _| pads.contains(*e));
    pad.look = if matches!(ctx, Ctx::Field | Ctx::Starter) { look.clamp_length_max(1.0) } else { Vec2::ZERO };

    // Release inputs that are no longer down (or whose controller disconnected).
    let gone: Vec<(Entity, Source)> = pad.held.keys().filter(|k| !down.contains(*k)).copied().collect();
    for k in gone {
        let released = pad.held.remove(&k).unwrap_or_default();
        for key in released {
            if !pad.held.values().any(|v| v.contains(&key)) {
                keys.release(key);
            }
        }
    }
    // Press inputs that just went down, mapped for the screen that is showing now.
    let mut fresh: Vec<(Entity, Source)> = down.into_iter().filter(|k| !pad.held.contains_key(k)).collect();
    fresh.sort_by_key(|(e, s)| (e.to_bits(), format!("{s:?}")));
    for k in fresh {
        let mapped = keys_for(ctx, k.1, p.battle_slice, &mut pad.row);
        for key in &mapped {
            keys.press(*key);
        }
        pad.held.insert(k, mapped);
    }
}

/// One HUD line of controller hints for the field/settings HUD (battle has its own, see battle_hint).
pub(super) fn hud_hint(pad: &Pad, p: &Preferences, s: &Simulation, starter: bool) -> String {
    if !pad.connected {
        return String::new();
    }
    if p.menu {
        let (_, label) = MENU_ROWS[pad.row % MENU_ROWS.len()];
        format!("\nController: D-pad up/down select, A toggle, B / Start close   >> {label}")
    } else if s.game.dialogue.is_some() {
        "\nController: A / B continue (Yes/No and choices: A = first, B = second)".into()
    } else if starter {
        "\nController: X Bulbasaur   Y Charmander   B Squirtle".into()
    } else {
        "\nController: L-stick / D-pad move   A interact   hold B run   R-stick look   LB / RB orbit   R3 reset view   Y rival battle   Start settings".into()
    }
}

pub(super) const BATTLE_HINT: &str =
    "\nController: A / B / X / Y = moves 1-4   LB Poke Ball   RB Run   Back return (A when over)";

// ---------------------------------------------------------------------------------------------
// `--pad-smoke`: drive a synthetic controller through Bevy's own gamepad pipeline (the same
// connection / raw button / raw axis messages gilrs emits for a real pad) and check that each
// mapping lands in the game. Writes pad-smoke-result.json next to the exe and exits (code 1 on
// any failed check). Saves and config.ini are not touched (QA mode + scratch config path).
// ---------------------------------------------------------------------------------------------
use bevy::input::gamepad::{GamepadAxis, GamepadConnection, GamepadConnectionEvent, RawGamepadAxisChangedEvent, RawGamepadButtonChangedEvent, RawGamepadEvent};
use bevy::render::view::screenshot::{Screenshot, save_to_disk};

#[derive(Resource)]
pub(super) struct PadSmoke {
    pub enabled: bool,
    report: std::path::PathBuf,
    frame: u32,
    step: usize,
    wait: u32,
    pad: Option<Entity>,
    starter: bool,
    mark: String,
    mark_f: f32,
    mark_n: usize,
    checks: Vec<serde_json::Value>,
}

impl PadSmoke {
    pub fn new(enabled: bool, report: std::path::PathBuf) -> Self {
        Self { enabled, report, frame: 0, step: 0, wait: 0, pad: None, starter: false, mark: String::new(), mark_f: 0., mark_n: 0, checks: vec![] }
    }
    fn check(&mut self, name: &str, ok: bool, detail: String) {
        eprintln!("[pad-smoke] {} {name}: {detail}", if ok { "PASS" } else { "FAIL" });
        self.checks.push(serde_json::json!({ "check": name, "passed": ok, "detail": detail }));
    }
}

pub(super) fn pad_smoke(
    mut t: ResMut<PadSmoke>,
    pad: Res<Pad>,
    pads: Query<(), With<Gamepad>>,
    keys: Res<ButtonInput<KeyCode>>,
    p: Res<Preferences>,
    s: Res<Simulation>,
    battle: Res<battle_screen::Screen>,
    session: Res<persistence::Session>,
    mut commands: Commands,
    mut connect: MessageWriter<GamepadConnectionEvent>,
    mut button: MessageWriter<RawGamepadButtonChangedEvent>,
    mut axis: MessageWriter<RawGamepadAxisChangedEvent>,
    mut raw: MessageWriter<RawGamepadEvent>,
    mut exit: MessageWriter<AppExit>,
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
    let pos = |s: &Simulation| format!("{:?} {:?} {:?}", s.game.map, s.game.position, s.free.position);
    let id = t.pad;
    let e = id.unwrap_or(Entity::PLACEHOLDER);
    // Same messages bevy_gilrs sends for a real pad: the wrapped RawGamepadEvent plus the specific one.
    let mut out: Vec<RawGamepadEvent> = Vec::new();
    let b = |button: GamepadButton, v: f32| RawGamepadEvent::from(RawGamepadButtonChangedEvent::new(e, button, v));
    let a = |ax: GamepadAxis, v: f32| RawGamepadEvent::from(RawGamepadAxisChangedEvent::new(e, ax, v));
    let step = t.step;
    t.step += 1;
    let finished = 'run: {
    match step {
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
            t.starter = slice_start::needs_starter(&p, &session) && s.game.dialogue.is_none();
            if t.starter {
                out.push(b(B::West, 1.0));
            }
            t.wait = 4;
        }
        2 => {
            out.push(b(B::West, 0.0));
            t.wait = 10;
        }
        3 => {
            if t.starter {
                let party = session.state.party.len();
                t.check("X picks the first starter", party > 0, format!("party size {party} after X"));
            } else {
                t.check("X picks the first starter", true, "skipped: no starter prompt in this session".into());
            }
            commands.spawn(Screenshot::primary_window()).observe(save_to_disk(t.report.with_file_name("pad-smoke-field.png")));
            t.mark = pos(&s);
            out.push(a(GamepadAxis::LeftStickY, 1.0));
            t.wait = 45;
        }
        4 => {
            out.push(a(GamepadAxis::LeftStickY, 0.0));
            t.wait = 30;
        }
        5 => {
            let now = pos(&s);
            let stuck = keys.pressed(KeyCode::ArrowUp);
            t.check("left stick walks", now != t.mark && !stuck, format!("before [{}] after [{}]; ArrowUp still held: {stuck}", t.mark, now));
            t.mark_f = p.angle;
            out.push(a(GamepadAxis::RightStickX, 1.0));
            t.wait = 30;
        }
        6 => {
            out.push(a(GamepadAxis::RightStickX, 0.0));
            if p.third_person && p.orbit {
                t.check("right stick turns the camera", p.angle < t.mark_f - 0.2, format!("angle {:.3} -> {:.3}", t.mark_f, p.angle));
            } else {
                t.check("right stick turns the camera", true, "skipped: third-person orbit is off in config".into());
            }
            t.wait = 5;
        }
        7 => {
            out.push(b(B::Start, 1.0));
            t.wait = 3;
        }
        8 => {
            out.push(b(B::Start, 0.0));
            t.check("Start opens settings", p.menu, format!("menu = {}", p.menu));
            out.push(b(B::DPadDown, 1.0));
            t.wait = 3;
        }
        9 => {
            out.push(b(B::DPadDown, 0.0));
            t.wait = 3;
        }
        10 => {
            out.push(b(B::DPadDown, 1.0));
            t.wait = 3;
        }
        11 => {
            out.push(b(B::DPadDown, 0.0));
            commands.spawn(Screenshot::primary_window()).observe(save_to_disk(t.report.with_file_name("pad-smoke-settings.png")));
            t.check("D-pad moves the settings cursor", pad.row == 2, format!("row = {} ({})", pad.row, MENU_ROWS[pad.row].1));
            t.mark = p.third_person.to_string();
            out.push(b(B::South, 1.0));
            t.wait = 3;
        }
        12 => {
            out.push(b(B::South, 0.0));
            let now = p.third_person.to_string();
            t.check("A toggles the selected setting", now != t.mark, format!("third_person {} -> {now}", t.mark));
            t.wait = 3;
        }
        13 => {
            out.push(b(B::South, 1.0));
            t.wait = 3;
        }
        14 => {
            out.push(b(B::South, 0.0));
            let now = p.third_person.to_string();
            t.check("A toggles it back", now == t.mark, format!("third_person restored to {now}"));
            out.push(b(B::East, 1.0));
            t.wait = 3;
        }
        15 => {
            out.push(b(B::East, 0.0));
            t.check("B closes settings", !p.menu, format!("menu = {}", p.menu));
            t.wait = 10;
        }
        16 => {
            if !p.battle_slice {
                t.check("Y opens the rival battle", true, "skipped: battle slice off in config".into());
                t.step = 22;
                break 'run false;
            }
            t.mark_n = battle.battle.turn as usize;
            out.push(b(B::North, 1.0));
            // Keep Y held across the screen change: it must stay the battle key, not become move 4.
            t.wait = 20;
        }
        17 => {
            let turn = battle.battle.turn as usize;
            t.check("Y opens the rival battle", battle.active, format!("battle.active = {}", battle.active));
            t.check("held button does not leak into the battle", turn == t.mark_n, format!("turn {} -> {turn} while Y stayed held", t.mark_n));
            commands.spawn(Screenshot::primary_window()).observe(save_to_disk(t.report.with_file_name("pad-smoke-battle.png")));
            out.push(b(B::North, 0.0));
            t.wait = 10;
        }
        18 => {
            t.mark_n = battle.battle.turn as usize * 10_000 + battle.battle.log.len();
            out.push(b(B::South, 1.0));
            t.wait = 3;
        }
        19 => {
            out.push(b(B::South, 0.0));
            t.wait = 60;
        }
        20 => {
            let now = battle.battle.turn as usize * 10_000 + battle.battle.log.len();
            t.check("A uses move 1 in battle", now > t.mark_n, format!("turn*10000+log {} -> {now}", t.mark_n));
            out.push(b(B::Select, 1.0));
            t.wait = 3;
        }
        21 => {
            out.push(b(B::Select, 0.0));
            t.wait = 10;
        }
        22 => {
            if p.battle_slice {
                t.check("Back returns from the rival battle", !battle.active, format!("battle.active = {}", battle.active));
            }
            out.push(RawGamepadEvent::Connection(GamepadConnectionEvent::new(e, GamepadConnection::Disconnected)));
            t.wait = 10;
        }
        _ => {
            let stuck: Vec<String> = keys.get_pressed().map(|k| format!("{k:?}")).collect();
            let gone = t.pad.is_some_and(|e| pads.get(e).is_err());
            t.check("disconnect releases everything", gone && stuck.is_empty(), format!("virtual pad removed: {gone}, other pads connected: {}, keys still down: {stuck:?}", pad.connected));
            let passed = t.checks.iter().all(|c| c["passed"] == true);
            let report = serde_json::json!({ "passed": passed, "frames": t.frame, "checks": t.checks });
            let _ = std::fs::write(&t.report, serde_json::to_string_pretty(&report).unwrap());
            exit.write(if passed { AppExit::Success } else { AppExit::error() });
            t.enabled = false;
            if !passed {
                // main() drops App::run()'s exit code, so fail the process explicitly for build.ps1.
                std::process::exit(1);
            }
        }
    }
    false
    };
    let _ = finished;
    for ev in out {
        match &ev {
            RawGamepadEvent::Connection(c) => { connect.write(c.clone()); }
            RawGamepadEvent::Button(x) => { button.write(x.clone()); }
            RawGamepadEvent::Axis(x) => { axis.write(x.clone()); }
        }
        raw.write(ev);
    }
}

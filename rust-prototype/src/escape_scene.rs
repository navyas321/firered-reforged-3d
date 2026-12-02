//! The ESCAPE ROPE's and DIG's effect in the field (BL-3258): the game's side of `firered_native_prototype::escape`, which holds
//! FireRed's rules (where it is allowed, the escape warp, the rope used up). USE on an ESCAPE ROPE in the BAG (bag_screen.rs) or
//! DIG from the party card (the field-moves piece calls [`EscapeScene::begin`]) starts it here: the line "RED used the ESCAPE
//! ROPE." waits for a press (gText_PlayerUsedVar2), the player spins for 60 frames (Task_EscapeRopeWarpOut: he turns S, W, N, E
//! with the wait between turns halving, `12 >> turns`), and the warp takes him to the escape warp.
//!
//! Not drawn here: FireRed lifts the player off the screen upward before the warp and fades the screen and the music
//! (WarpOutObjectEventUpwards, WarpFadeOutScreen); this game's warp is the map load the field makes at every warp.
use super::*;
use firered_native_prototype::{Cell, escape::Destination};

/// What starts the effect.
pub(super) struct Begin {
    pub dest: Destination,
    /// The line said first, waiting for a press: the ESCAPE ROPE's (DIG's own is the party card's).
    pub line: Option<String>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Stage {
    Line,
    Spin,
}

struct Active {
    dest: Destination,
    stage: Stage,
    frames: u32,
    acc: f32,
    turns: u32,
    delay: u32,
}

#[derive(Resource, Default)]
pub(super) struct EscapeScene {
    start: Option<Begin>,
    active: Option<Active>,
}

impl EscapeScene {
    /// Starts the effect (the ESCAPE ROPE from the BAG; DIG from the party card).
    pub fn begin(&mut self, begin: Begin) {
        self.start = Some(begin);
    }
    pub fn busy(&self) -> bool {
        self.start.is_some() || self.active.is_some()
    }
}

/// The keys that dismiss FireRed's text (A or B).
const PRESS: [KeyCode; 4] = [KeyCode::Space, KeyCode::Enter, KeyCode::Backspace, KeyCode::ShiftLeft];

/// sSpinDirections (field_effect.c): south to west to north to east.
fn spun(d: Cell) -> Cell {
    match (d.0, d.1) {
        (0, 1) => Cell(-1, 0),
        (-1, 0) => Cell(0, -1),
        (0, -1) => Cell(1, 0),
        _ => Cell(0, 1),
    }
}

pub(super) fn drive(
    mut scene: ResMut<EscapeScene>,
    mut keys: ResMut<ButtonInput<KeyCode>>,
    mut s: ResMut<Simulation>,
    mut session: ResMut<persistence::Session>,
    mut field: ResMut<field_screen::Field>,
    battle: Res<battle_screen::Screen>,
    time: Res<Time>,
) {
    let scene = &mut *scene;
    if let Some(b) = scene.start.take() {
        if scene.active.is_none() && !battle.active {
            s.game.script_locked = true;
            let stage = if let Some(line) = b.line {
                s.game.dialogue = Some((String::new(), vec![line], 0));
                Stage::Line
            } else {
                Stage::Spin
            };
            scene.active = Some(Active { dest: b.dest, stage, frames: 0, acc: 0., turns: 0, delay: 0 });
            // The press that used the rope is not the press that dismisses its line.
            keys.clear();
            return;
        }
    }
    let Some(a) = scene.active.as_mut() else { return };
    if battle.active {
        scene.active = None;
        return;
    }
    let press = PRESS.iter().any(|k| keys.just_pressed(*k));
    keys.clear();
    if a.stage == Stage::Line {
        if press {
            s.game.dialogue = None;
            a.stage = Stage::Spin;
        }
        return;
    }
    a.acc += time.delta_secs() * 60.;
    while a.acc >= 1. {
        a.acc -= 1.;
        a.frames += 1;
        // SpinObjectEvent: turn, then wait 12 >> turns frames (turns up to 12).
        if a.delay > 0 {
            a.delay -= 1;
        }
        if a.delay == 0 {
            s.game.facing = spun(s.game.facing);
            a.turns = (a.turns + 1).min(12);
            a.delay = 12 >> a.turns;
        }
        if a.frames >= 60 {
            break;
        }
    }
    if a.frames < 60 {
        return;
    }
    let dest = a.dest.clone();
    scene.active = None;
    if let Err(e) = field_screen::warp_to(&mut field, &mut session, &mut s, &dest.map, dest.cell) {
        session.error = format!("The escape warp failed: {e}");
        eprintln!("{}", session.error);
        s.game.script_locked = false;
    }
}

//! The ESCAPE ROPE's effect in the field (BL-3258): the game's side of `firered_native_prototype::escape`, which holds FireRed's rules
//! (where it is allowed, the escape warp, the rope used up). USE on an ESCAPE ROPE in the BAG (bag_screen.rs) starts it here; DIG will
//! start it from the party card's table (the field-moves piece calls [`EscapeScene::begin`]). Both ends are FireRed's
//! (field_effect.c 2086-2330):
//!
//! - the line "RED used the ESCAPE ROPE." waits for a press (gText_PlayerUsedVar2);
//! - the spin, 60 frames: he turns S, W, N, E, the wait between turns `12 >> turns`; SE_WARP_IN at the 20th frame;
//! - the lift (WarpOutObjectEventUpwards): up 8 pixels a frame to 88 above, 5.5 tiles, 11 frames;
//! - the warp: the map load of any warp (`Game::warps`); the screen's fade is the plain map load's;
//! - the arrival (FieldCallback_EscapeRopeExit, Task_EscapeRopeWarpIn): SE_WARP_OUT, he is 88 pixels above and comes down 4 a frame, 22
//!   frames, spinning after 8 frames until 50 have passed and he faces south again; SE_CLICK as he lands; he is held until it ends.
//!
//! The lift is drawn by the player's model (models.rs reads [`PlayerLift`]); the camera stays where he was.
use super::*;
use firered_native_prototype::{Cell, escape::Destination};

/// How high the player's model is lifted above his cell, in tiles (the lift and the arrival of the escape effect); 0 otherwise.
#[derive(Resource, Default)]
pub(super) struct PlayerLift(pub f32);

/// What starts the effect.
pub(super) struct Begin {
    pub dest: Destination,
    /// The line said first, waiting for a press: the ESCAPE ROPE's (DIG's own is the party card's).
    pub line: Option<String>,
}

/// Where the effect stands, for the hidden run's pictures.
#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub(super) enum Phase {
    #[default]
    Idle,
    Line,
    Spin,
    Lift,
    /// The warp has been taken; the player comes down and spins.
    Land,
    /// He has landed (the field's entry scripts may still hold him).
    Done,
}

struct Active {
    dest: Destination,
    acc: f32,
    frames: u32,
    turns: u32,
    delay: u32,
    /// Pixels the model is above its cell (FireRed's y offset, 16 to a tile).
    lift_px: f32,
    /// The arrival's own timer and whether its spin has ended.
    timer: u32,
    spin_ended: bool,
}

#[derive(Resource, Default)]
pub(super) struct EscapeScene {
    start: Option<Begin>,
    active: Option<Active>,
    pub phase: Phase,
    /// The model's lift in tiles now (for the pictures).
    pub lift: f32,
}

impl EscapeScene {
    /// Starts the effect (the ESCAPE ROPE from the BAG; DIG from the party card's table).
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

/// SpinObjectEvent: turn, then wait `12 >> turns` frames (turns up to 12).
fn spin_step(a: &mut Active, facing: &mut Cell) {
    if a.delay > 0 {
        a.delay -= 1;
    }
    if a.delay == 0 {
        *facing = spun(*facing);
        a.turns = (a.turns + 1).min(12);
        a.delay = 12 >> a.turns;
    }
}

/// DIG (fldeff_dig.c): the party card started the Pokemon's scene (field_screen.rs `FieldMoveFx`) and left the destination in
/// `Field::dig`. FldEff_UseDig shows the Pokemon, then StartDigFieldEffect runs the same Task_UseDigEscapeRopeOnField as the rope,
/// with no line of its own: once the scene is released (the Pokemon has done its move) the effect begins, the Pokemon going back
/// while he spins. [`drive`] asks first thing each frame.
fn dig_ready(field: &mut field_screen::Field, scene: &mut EscapeScene, s: &mut Simulation, battle: &battle_screen::Screen) {
    if field.dig.is_none() {
        return;
    }
    if battle.active || scene.busy() {
        field.dig = None;
        s.game.script_locked = false;
        return;
    }
    if field.fx.as_ref().is_some_and(|fx| !firered_native_prototype::field_move::released(fx.frames)) {
        return;
    }
    if let Some(dest) = field.dig.take() {
        scene.begin(Begin { dest, line: None });
    }
}

#[allow(clippy::too_many_arguments)]
pub(super) fn drive(
    mut scene: ResMut<EscapeScene>,
    mut lift: ResMut<PlayerLift>,
    mut keys: ResMut<ButtonInput<KeyCode>>,
    mut s: ResMut<Simulation>,
    mut session: ResMut<persistence::Session>,
    mut field: ResMut<field_screen::Field>,
    battle: Res<battle_screen::Screen>,
    time: Res<Time>,
    fade: Option<Res<super::fade::Fade>>,
) {
    let scene = &mut *scene;
    dig_ready(&mut field, scene, &mut s, &battle);
    if let Some(b) = scene.start.take() {
        if scene.active.is_none() && !battle.active {
            s.game.script_locked = true;
            scene.phase = if let Some(line) = b.line {
                s.game.dialogue = Some((String::new(), vec![line], 0));
                Phase::Line
            } else {
                Phase::Spin
            };
            scene.active = Some(Active { dest: b.dest, acc: 0., frames: 0, turns: 0, delay: 0, lift_px: 0., timer: 0, spin_ended: false });
            // The press that used the rope is not the press that dismisses its line.
            keys.clear();
            return;
        }
    }
    let Some(a) = scene.active.as_mut() else {
        lift.0 = 0.;
        if scene.phase == Phase::Done {
            scene.phase = Phase::Idle;
        }
        return;
    };
    if battle.active {
        scene.active = None;
        scene.phase = Phase::Idle;
        lift.0 = 0.;
        return;
    }
    let press = PRESS.iter().any(|k| keys.just_pressed(*k));
    keys.clear();
    if scene.phase == Phase::Line {
        if press {
            s.game.dialogue = None;
            scene.phase = Phase::Spin;
        }
        return;
    }
    // He arrives in the picture, not behind the map's dark: the descent waits while the screen is still mostly dark (the arrival fade
    // is held up to 0.6 s for the new place, longer than the 22 frames he takes to land).
    if scene.phase == Phase::Land && fade.as_ref().is_some_and(|f| f.alpha() > 0.3) {
        a.acc = 0.;
        lift.0 = a.lift_px / 16.;
        scene.lift = lift.0;
        return;
    }
    a.acc += time.delta_secs() * 60.;
    // Each pass is one game frame (60 a second).
    while a.acc >= 1. {
        a.acc -= 1.;
        match scene.phase {
            Phase::Spin => {
                a.frames += 1;
                if a.frames == 20 {
                    super::sound_device::ask("escape.spin");
                }
                spin_step(a, &mut s.game.facing);
                if a.frames >= 60 {
                    scene.phase = Phase::Lift;
                }
            }
            Phase::Lift => {
                a.lift_px += 8.;
                if a.lift_px >= 88. {
                    // The warp: the map load of any warp; he arrives on foot (ResetInitialPlayerAvatarState).
                    firered_native_prototype::escape::reset_avatar(&mut s.game);
                    let dest = a.dest.clone();
                    if let Err(e) = field_screen::warp_to(&mut field, &mut session, &mut s, &dest.map, dest.cell) {
                        session.error = format!("The escape warp failed: {e}");
                        eprintln!("{}", session.error);
                        s.game.script_locked = false;
                        scene.active = None;
                        scene.phase = Phase::Idle;
                        lift.0 = 0.;
                        return;
                    }
                    scene.phase = Phase::Land;
                    a.lift_px = 88.;
                    a.timer = 0;
                    a.turns = 0;
                    a.delay = 0;
                    super::sound_device::ask("escape.arrive");
                }
            }
            Phase::Land => {
                // Held until he has landed and the map's own entry scripts are over.
                s.game.script_locked = true;
                if a.lift_px > 0. {
                    a.lift_px -= 4.;
                    if a.lift_px <= 0. {
                        a.lift_px = 0.;
                        super::sound_device::ask("escape.land");
                    }
                }
                if a.timer < 8 {
                    a.timer += 1;
                } else if !a.spin_ended {
                    a.timer += 1;
                    spin_step(a, &mut s.game.facing);
                    if a.timer >= 50 && s.game.facing == Cell(0, 1) {
                        a.spin_ended = true;
                    }
                }
                if a.lift_px <= 0. && a.spin_ended {
                    scene.phase = Phase::Done;
                }
            }
            _ => {}
        }
        if scene.phase == Phase::Done {
            break;
        }
    }
    lift.0 = a.lift_px / 16.;
    scene.lift = lift.0;
    if scene.phase == Phase::Done {
        scene.active = None;
        lift.0 = 0.;
        scene.lift = 0.;
        // He is let go once the map's entry scripts have run (the field holds him until then).
        if !field.entering() {
            s.game.script_locked = false;
        }
    }
}

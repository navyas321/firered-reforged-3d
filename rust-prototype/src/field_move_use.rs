//! D-583 / D-585 (owner 12-07; design HM-whole-fix.md 2.3): the ONE entry for "a technique is used" under Modern. Whoever starts it (A at a tree, a
//! rock, a boulder, the water, a waterfall; the dark cave's FLASH; the party card; the town map's FLY) calls `begin` with who does it
//! (`field_move::pick`'s answer) and what follows; the line `field_move::use_line` waits for a press; then `drive` starts what follows, with
//! the scene's code that is already there. FireRed original never comes here: its scripts say their own lines.
use super::*;
use firered_native_prototype::escape::Destination;
use firered_native_prototype::field_move::{self, Doer};

/// What follows the line.
#[derive(Clone, Debug)]
pub(super) enum Then {
    /// A tree or a rock: FireRed's effect script with the object it works on (`effect` is its field-effect entry, after the "used" line).
    Script { effect: &'static str, object: u16 },
    /// The jump onto the water.
    Surf,
    /// The climb.
    Waterfall,
    /// Light the cave.
    Flash,
    /// CUT before the Dotted Hole's door in Ruin Valley: the scene, then the door opens (field_screen.rs `dotted_door`).
    DottedHoleDoor,
    /// STRENGTH: the scene only; pushing stays always on.
    Strength,
    /// FLY: the Pokemon takes him up and away to the destination.
    Fly(Destination),
}

pub(super) struct HmUse {
    pub k: usize,
    pub who: Doer,
    pub then: Then,
    /// The line is up and the press that started it has been taken.
    armed: bool,
    /// The scene of a STRENGTH use is playing: control returns when it is over.
    running: bool,
}

const PRESS: [KeyCode; 4] = [KeyCode::Space, KeyCode::Enter, KeyCode::Backspace, KeyCode::ShiftLeft];

/// Starts a use: the line goes up and the player is held. False (nothing started) while another scene or script runs.
pub(super) fn begin(field: &mut field_screen::Field, s: &mut Simulation, session: &persistence::Session, k: usize, who: Doer, then: Then) -> bool {
    if field.hm_use.is_some() || field.fx.is_some() || field.vm.is_some() || field.surf_use.is_some() || field.waterfall_use || field.flash_use {
        return false;
    }
    let line = field_move::use_line(&session.data, &session.state, k, who);
    s.game.dialogue = Some((String::new(), vec![line], 0));
    s.game.script_locked = true;
    field.hm_use = Some(HmUse { k, who, then, armed: false, running: false });
    true
}

/// The kind a use shows (the scene's model): the team Pokemon's own, or the lent default's.
fn species_of(session: &persistence::Session, who: Doer) -> Option<u16> {
    who.species(&session.state.party)
}

/// One frame: the line waits for a press, then what follows starts. A battle that starts clears the use.
pub(super) fn drive(
    mut s: ResMut<Simulation>,
    session: Res<persistence::Session>,
    mut field: ResMut<field_screen::Field>,
    battle: Res<battle_screen::Screen>,
    mut keys: ResMut<ButtonInput<KeyCode>>,
) {
    let s = &mut *s;
    let Some(mut u) = field.hm_use.take() else { return };
    if battle.active {
        s.game.dialogue = None;
        s.game.script_locked = false;
        return;
    }
    if u.running {
        // The STRENGTH scene: held until the Pokemon has gone back.
        if field.fx.is_none() {
            s.game.script_locked = false;
        } else {
            field.hm_use = Some(u);
        }
        return;
    }
    if !u.armed {
        // The press that used the technique is not the press that dismisses its line.
        u.armed = true;
        keys.clear();
        field.hm_use = Some(u);
        return;
    }
    let press = PRESS.iter().any(|k| keys.just_pressed(*k));
    keys.clear();
    if !press {
        field.hm_use = Some(u);
        return;
    }
    s.game.dialogue = None;
    let target = s.game.position.offset(s.game.facing);
    let lent = match u.who {
        Doer::Lent(species) => Some(species),
        Doer::Team(_) => None,
    };
    let move_id = field_move::move_id(&session.data, u.k);
    match u.then.clone() {
        Then::Script { effect, object } => {
            field.field_move = Some((object, u.who.slot()));
            field.field_lent = lent;
            s.game.pending_script = Some((effect.into(), String::new()));
            s.game.script_locked = true;
        }
        Then::Surf => {
            s.game.script_locked = false;
            if !super::surf_field::begin(&mut field, s, &session.data, &session.state.party, u.who) {
                s.game.script_locked = false;
            }
        }
        Then::Waterfall => {
            s.game.script_locked = false;
            if !super::surf_field::begin_waterfall(&mut field, s, &session.data, &session.state.party, u.who) {
                s.game.script_locked = false;
            }
        }
        Then::Flash => {
            if let Some(species) = species_of(&session, u.who) {
                field.fx = Some(field_screen::FieldMoveFx::new(u.who.slot(), species, move_id, target));
                field.flash_use = true;
                s.game.script_locked = true;
            } else {
                s.game.script_locked = false;
            }
        }
        Then::DottedHoleDoor => {
            if let Some(species) = species_of(&session, u.who) {
                field.fx = Some(field_screen::FieldMoveFx::new(u.who.slot(), species, move_id, target));
                field.dotted_door = true;
                s.game.script_locked = true;
            } else {
                s.game.script_locked = false;
            }
        }
        Then::Strength => {
            if let Some(species) = species_of(&session, u.who) {
                field.fx = Some(field_screen::FieldMoveFx::new(u.who.slot(), species, move_id, target));
                u.running = true;
                field.hm_use = Some(u);
            } else {
                s.game.script_locked = false;
            }
        }
        Then::Fly(dest) => {
            if let Some(species) = species_of(&session, u.who) {
                field.fx = Some(field_screen::FieldMoveFx::flying(u.who.slot(), species, move_id, target));
                field.dig = Some(dest);
                s.game.script_locked = true;
            } else {
                s.game.script_locked = false;
            }
        }
    }
}

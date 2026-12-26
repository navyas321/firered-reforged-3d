//! SURF's and STRENGTH's part of the field (0.17.0, Modern only; surf.rs and strength.rs say the rules and FireRed's lines): once a frame,
//! after the game's ticks, this takes what they left for the field to answer, and keeps the avatar's state as FireRed keeps it.
//! - A boulder pushed (`pending_push`): the room's people move it (Actors::push_boulder) and its sound is played;
//! - A at the water (`pending_surf`): fast water answers FireRed's own script; water to surf on starts the Pokemon's scene (the field move's
//!   scene of field_move.rs, FH-17's Pokemon) and, once it is released, the jump onto the water (Game::start_surf);
//! - the avatar's state (surf::keep): on the water he is surfing, with FH-17's Pokemon, else he is not.
use super::*;
use firered_native_prototype::core::Data;
use firered_native_prototype::field_move::{self, SURF, WATERFALL};
use firered_native_prototype::surf::{self, Ask, Surfer};

/// Whether a Pokemon of this kind can carry him on the water as the made files have it (the kind's ride model for the water).
fn fits(catalog: &models::Catalog, species: u16) -> bool {
    catalog.water_mount(species).is_some()
}

/// The scene for the party card's SURF or A at the water: `who` comes out beside him, and when it is released he jumps onto the water on
/// it. Returns false (nothing started) while another scene runs.
pub(super) fn begin(field: &mut field_screen::Field, s: &mut Simulation, data: &Data, party: &[firered_native_prototype::core::Pokemon], who: field_move::Doer) -> bool {
    let (Some(species), Some(surfer)) = (who.species(party), Surfer::of(who, party)) else { return false };
    if field.fx.is_some() || field.surf_use.is_some() || field.active() {
        return false;
    }
    let target = s.game.position.offset(s.game.facing);
    field.fx = Some(field_screen::FieldMoveFx::new(who.slot(), species, field_move::move_id(data, SURF), target));
    field.surf_use = Some(surfer);
    s.game.script_locked = true;
    true
}

/// The scene for the party card's WATERFALL or A at the waterfall: `who` comes out beside him, and when it is released he climbs
/// (Game::start_waterfall). Returns false (nothing started) while another scene runs.
pub(super) fn begin_waterfall(field: &mut field_screen::Field, s: &mut Simulation, data: &Data, party: &[firered_native_prototype::core::Pokemon], who: field_move::Doer) -> bool {
    let Some(species) = who.species(party) else { return false };
    if field.fx.is_some() || field.surf_use.is_some() || field.waterfall_use || field.active() {
        return false;
    }
    let target = s.game.position.offset(s.game.facing);
    field.fx = Some(field_screen::FieldMoveFx::new(who.slot(), species, field_move::move_id(data, WATERFALL), target));
    field.waterfall_use = true;
    s.game.script_locked = true;
    true
}

/// What A found at a waterfall, if it found one (surf.rs Ask::Waterfall or Ask::WallOfWater).
fn ask_waterfall(game: &firered_native_prototype::Game) -> Option<surf::Ask> {
    game.pending_surf.filter(|a| matches!(a, surf::Ask::Waterfall | surf::Ask::WallOfWater))
}

/// FallWarpEffect_7 (field_effect.c 1283-1287, run by FieldCB_FallWarpExit, 1155): a player who fell onto the water of the Seafoam Islands' B3F or B4F lands surfing, with FH-17's
/// Pokemon (as ForcePlayerToStartSurfing): the party's knower of SURF whose model can carry him (`fit`, the test `surf::keep` applies), else the
/// technique's lent one. `Field::scene` marks the landing; the carrier is chosen here, where the model catalog is.
pub(super) fn land_from_fall(field: &mut field_screen::Field, s: &mut Simulation, session: &persistence::Session, fit: &dyn Fn(u16) -> bool) {
    if !std::mem::take(&mut field.fall_landing) || s.game.surf.is_some() {
        return;
    }
    let who = field_move::pick(&session.data, &session.state, SURF, None, &|m| fit(m.species));
    s.game.surf = who.and_then(|who| Surfer::of(who, &session.state.party));
    s.game.mount = None;
}

/// D-570(1): the truck of the empty dock has been pushed and stands still: its place shows what lay under it (mew_truck.rs). What
/// the flag stands there comes in this frame and shuts its cells: no script runs, so the script loop's remaking never would.
pub(super) fn truck_comes_to_rest(field: &mut field_screen::Field, s: &mut Simulation, state: &mut firered_native_prototype::core::State) {
    if firered_native_prototype::mew_truck::settle(&mut field.actors, state) {
        field.actors.spawn_cleared(state);
        field.actors.sync(&mut s.world, state);
        s.dirty = true;
    }
}

pub(super) fn drive(
    mut s: ResMut<Simulation>,
    mut session: ResMut<persistence::Session>,
    mut field: ResMut<field_screen::Field>,
    catalog: Res<models::Catalog>,
    battle: Res<battle_screen::Screen>,
    mut sound: ResMut<sound_device::SoundPlayer>,
) {
    let s = &mut *s;
    land_from_fall(&mut field, s, &session, &|species| fits(&catalog, species));
    // A boulder pushed: the people of the room move it.
    if let Some((at, d)) = s.game.pending_push.take() {
        let seen = s.game.leaving_seen.take();
        if field.actors.push_boulder(at, d) {
            if let Some((cell, leaving)) = seen {
                eprintln!("stale leaving ignored: {} ({},{}) leaving ({},{})", s.game.map, cell.0, cell.1, leaving.0, leaving.1);
            }
            sound.sounds.effect(firered_native_prototype::strength::PUSH_SOUND);
        } else {
            s.game.pushing = 0;
        }
    }
    // D-570(1): the truck of the empty dock has been pushed and stands still: its place now shows what lay under it (mew_truck.rs).
    truck_comes_to_rest(&mut field, s, &mut session.state);
    // A at the waterfall (GetInteractedWaterScript): Modern: the badge and the HM (FH-15) and a surfer moving north start the climb with
    // FH-17's Pokemon, one press, no question (FH-5); anything else is FireRed's own wall of water (EventScript_CantUseWaterfall).
    // FireRed original: FireRed's own scripts as GetInteractedWaterScript picks them: with FLAG_BADGE07_GET and a surfer moving north,
    // EventScript_Waterfall (the party's own WATERFALL, the question, the effect), else the wall of water.
    if ask_waterfall(&s.game).is_some() {
        let ask = s.game.pending_surf.take();
        if !battle.active && s.game.pending_script.is_none() && field.fx.is_none() && !field.active() {
            if session.state.rules().no_hms() {
                if ask == Some(surf::Ask::Waterfall) && field_move::is_on(&session.data, &session.state, WATERFALL) {
                    if let Some(who) = field_move::pick(&session.data, &session.state, WATERFALL, None, &|_| true) {
                        super::field_move_use::begin(&mut field, s, &session, WATERFALL, who, super::field_move_use::Then::Waterfall);
                    }
                } else {
                    s.game.pending_script = Some((surf::CANT_USE_WATERFALL.into(), String::new()));
                    s.game.script_locked = true;
                }
            } else {
                let script = if ask == Some(surf::Ask::Waterfall) && !field_move::badge_missing(&session.state, WATERFALL) { surf::WATERFALL_SCRIPT } else { surf::CANT_USE_WATERFALL };
                s.game.pending_script = Some((script.into(), String::new()));
                s.game.script_locked = true;
            }
        }
    }
    // A boulder that has come to rest on a hole falls through (HandleBoulderFallThroughHole): it is removed with its own flag set, and the
    // room below shows its own (both flags are the fall's: actors.rs boulders_through_holes).
    field.actors.advance_falls(&mut s.world);
    for _ in field.actors.boulders_through_holes(&s.world, &mut session.state) {
        sound.sounds.effect("SE_FALL");
        s.dirty = true;
    }
    // A boulder at rest on a floor switch (Victory Road) runs the coord event of its cell.
    {
        let can_run = s.game.pending_script.is_none() && !field.active();
        let f = &mut *field;
        let coords = f.actor_data.maps.get(&s.game.map).map(|m| m.coords.as_slice()).unwrap_or(&[]);
        let scripts = f.actors.boulder_buttons(&s.world, coords, can_run);
        if let Some(script) = scripts.into_iter().next() {
            s.game.pending_script = Some((script, String::new()));
            s.game.script_locked = true;
        }
    }
    // A at the water.
    if let Some(ask) = s.game.pending_surf.take() {
        if !battle.active && s.game.pending_script.is_none() && field.fx.is_none() && !field.active() && !session.state.rules().no_hms() {
            // FireRed original: the HMs keep the field: GetInteractedWaterScript's own scripts (surf.rs original_script).
            if let Some(script) = surf::original_script(&session.data, &session.state, ask) {
                s.game.pending_script = Some((script.into(), String::new()));
                s.game.script_locked = true;
            }
        } else if !battle.active && s.game.pending_script.is_none() && field.fx.is_none() && !field.active() && field_move::is_on(&session.data, &session.state, SURF) {
            match ask {
                // GetInteractedWaterScript: the script FireRed says for fast water.
                Ask::TooFast => {
                    s.game.pending_script = Some((surf::CURRENT_TOO_FAST.into(), String::new()));
                    s.game.script_locked = true;
                }
                // A waterfall is answered above, before this.
                Ask::Waterfall | Ask::WallOfWater => {}
                // FH-5: one press, no question: FH-17's Pokemon comes out and he jumps onto the water on it.
                Ask::Surf => {
                    if let Some(who) = field_move::pick(&session.data, &session.state, SURF, None, &|m| fits(&catalog, m.species)) {
                        super::field_move_use::begin(&mut field, s, &session, SURF, who, super::field_move_use::Then::Surf);
                    }
                }
            }
        }
    }
    // The scene is released: the climb.
    if field.waterfall_use {
        let released = field.fx.as_ref().is_none_or(|fx| field_move::released(fx.frames));
        if battle.active {
            field.waterfall_use = false;
            field.fx = None;
            s.game.script_locked = false;
        } else if released {
            field.waterfall_use = false;
            field.fx = None;
            s.game.script_locked = false;
            if s.game.start_waterfall(&s.world) && s.free_active {
                s.free.begin_motion();
            }
        } else {
            // FireRed's script has ended with the effect begun (Task_UseWaterfall): he is held until the Pokemon has done its move.
            s.game.script_locked = true;
        }
    }
    // The scene is released: the jump onto the water.
    if let Some(surfer) = field.surf_use {
        let released = field.fx.as_ref().is_none_or(|fx| field_move::released(fx.frames));
        if battle.active {
            field.surf_use = None;
            field.fx = None;
            s.game.script_locked = false;
        } else if released {
            field.surf_use = None;
            field.fx = None;
            s.game.script_locked = false;
            if s.game.start_surf(&s.world, surfer) && s.free_active {
                s.free.begin_motion();
            }
        } else {
            // EventScript_UseSurf has ended with the effect begun: he is held until the Pokemon has done its move.
            s.game.script_locked = true;
        }
    }
    // The avatar's state, and the mirror of STRENGTH.
    surf::keep(&mut s.game, &s.world, &session.data, &session.state, &|species| fits(&catalog, species));
}

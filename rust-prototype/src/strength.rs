//! STRENGTH without an HM (0.17.0; design FIELD-no-hms.md FH-5, FH-6, FH-15), Modern only: boulders move when they are pushed, in every
//! room, once the player holds the RAINBOW BADGE and has been given the HM (field_move::is_on); nothing is switched on per room.
//!
//! FireRed's own lines this stands on (all read at the pinned decomp):
//! - field_player_avatar.c TryPushBoulder (called from CheckForObjectEventCollision when the way is blocked by an object): with
//!   FLAG_SYS_USE_STRENGTH set, an object of graphics PUSHABLE_BOULDER ahead is pushed one cell the way the player walks when the boulder's own
//!   collision there says none (terrain, height, objects) and the cell is not a cave door (MB_CAVE_DOOR); then StartStrengthAnim;
//! - Task_BumpBoulder: the player walks in place while the boulder walks slower (GetWalkSlowerMovementAction, 32 frames: QL_TryRecordNPCStep
//!   WithDuration32), the SE_M_STRENGTH sound at the start; the controls are locked until both are done;
//! - data/scripts/field_moves.inc EventScript_StrengthBoulder: A at a boulder says CantMoveBoulder without the badge, and
//!   AlreadyUsedStrength once the flag is set (the flag is set for good under Modern, field_screen.rs).
//! NOT built here, said plainly: a boulder pushed onto a hole (MB_FALL_WARP, HandleBoulderFallThroughHole) and the Victory Road switches: no map
//! of the world has either yet (the maps with those boulders are not imported); the dust (FLDEFF_DUST). A boulder comes back to its place
//! when the room is entered again (FH-11): the room's people are made anew at each entry.
use crate::{collision, Cell, Collision, Game, World};

/// GetWalkSlowerMovementAction: the boulder (and the player walking in place) take 32 frames.
pub const PUSH_FRAMES: u8 = 32;
/// The dock's truck is heavier than a boulder: its push is long enough to be seen to start, roll and come to rest (BUG-5e1a7c71, the owner:
/// "still looks janky"; our own thing, FireRed has no such truck to push).
pub const TRUCK_PUSH_FRAMES: u8 = 90;

/// The frames the thing with this script walks its one cell in.
pub fn push_frames(script: &str) -> u8 {
    if script == crate::mew_truck::TRUCK_SCRIPT { TRUCK_PUSH_FRAMES } else { PUSH_FRAMES }
}
/// MB_CAVE_DOOR, the one non-animated door (MetatileBehavior_IsNonAnimDoor): a boulder is not pushed onto it.
const MB_CAVE_DOOR: u16 = 0x60;
/// The sound of the push (SE_M_STRENGTH).
pub const PUSH_SOUND: &str = "SE_M_STRENGTH";

/// The pace (cells a second) RED walks in place at while he pushes (Task_BumpBoulder: in place for as long as the thing walks); None else.
pub fn push_pace(game: &Game) -> Option<f32> {
    // The dock's truck rolls on out of his hands: there the push is over for him, with the truck still on its way.
    let gone = game.map == crate::mew_truck::DOCK && crate::mew_truck::roll(f32::from(TRUCK_PUSH_FRAMES.saturating_sub(game.pushing)) / f32::from(TRUCK_PUSH_FRAMES)) > crate::mew_truck::HANDS;
    (game.pushing > 0 && !gone).then(|| crate::gait::step_pace(1.0, u16::from(PUSH_FRAMES)))
}

impl Game {
    /// TryPushBoulder for the step `d` the player takes into the cell ahead: true, and the push begun (`pending_push` names the boulder's
    /// cell and the way; the player faces it and walks in place for PUSH_FRAMES), when STRENGTH is on, a boulder stands still there, and its
    /// own collision one cell further says none. False and nothing changed otherwise.
    pub fn push_boulder(&mut self, world: &World, d: Cell) -> bool {
        if !self.strength || self.motion.is_some() || self.pushing > 0 {
            return false;
        }
        let Some((id, at)) = world.destination(&self.map, self.position.offset(d)) else { return false };
        if id != self.map {
            return false;
        }
        let m = world.map(&id);
        let stands = |at: Cell| m.npcs.iter().find(|n| n.at == at && !n.invisible && n.pushable());
        // The dock's truck is drawn over its object's row and the one north of it, its back's middle on their seam: both take the push.
        let side = || stands(at.offset(crate::SOUTH)).filter(|n| d == crate::EAST && n.script == crate::mew_truck::TRUCK_SCRIPT);
        let Some(boulder) = stands(at).or_else(side) else { return false };
        let at = boulder.at;
        // The boulder never leaves its map and never goes onto a door of a cave; its own collision (height, terrain, objects) decides the rest.
        let to = at.offset(d);
        if world.destination(&id, to) != Some((id.clone(), to)) || m.behavior(to) == MB_CAVE_DOOR {
            return false;
        }
        // The dock's truck goes one way, east, onto its own ground, shut to walking as that is; a boulder where its own collision lets it.
        if boulder.script == crate::mew_truck::TRUCK_SCRIPT {
            if d != crate::EAST {
                return false;
            }
        } else if collision(world, &id, at, boulder.elevation, d) != Collision::None {
            return false;
        }
        self.leaving_seen = boulder.leaving.map(|l| (at, l));
        self.facing = d;
        self.continuous = false;
        self.pushing = push_frames(&boulder.script);
        self.pending_push = Some((at, d));
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Input, WEST};

    /// TryPushBoulder through the player's own key: in the Warden's house he stands east of the boulder and walks west. With STRENGTH on
    /// the push begins (he walks in place for PUSH_FRAMES, the field takes the boulder's cell and the way); with it off nothing happens.
    #[test]
    fn walking_at_a_boulder_pushes_it_only_with_strength_on() {
        let w = World::load(&crate::game_data("world.json")).unwrap();
        let mut g = Game::new(&w, "safari_wardens_house");
        g.position = Cell(12, 6);
        g.facing = WEST;
        g.strength = false;
        g.tick(&w, Input { direction: Some(WEST), run: false, interact: false });
        assert!(g.pending_push.is_none() && g.pushing == 0 && g.motion.is_none(), "STRENGTH off: it stays");
        g.strength = true;
        g.tick(&w, Input { direction: Some(WEST), run: false, interact: false });
        assert_eq!(g.pending_push, Some((Cell(11, 6), WEST)));
        assert_eq!((g.pushing, g.position, g.facing), (PUSH_FRAMES, Cell(12, 6), WEST));
        assert!(g.busy(), "the controls are locked until the push is done");
        for _ in 0..PUSH_FRAMES {
            g.tick(&w, Input::default());
        }
        assert!(!g.busy());
        assert_eq!(g.position, Cell(12, 6), "he walked in place");
    }
    /// STRENGTH under each preset. FireRed original (the HMs kept): FireRed's own EventScript_StrengthBoulder runs on the runner: with the
    /// RAINBOWBADGE's flag (BADGE04) and a party Pokemon that knows STRENGTH it asks, starts FLDEFF_USE_STRENGTH for that party slot and
    /// sets FLAG_SYS_USE_STRENGTH, and only then do boulders move (`keep` mirrors the flag; the map's entry clears it); with no badge it asks
    /// nothing and sets nothing. Modern: boulders move with the badge and the HM held, no script, no flag.
    #[test]
    fn under_firered_original_the_boulder_script_sets_the_flag_that_moves_boulders_and_modern_needs_none() {
        use crate::core::{Data as Core, OtId, Pokemon, Rules, State};
        use crate::field::{Data as Scripts, Host, Step, Vm};
        let (w, d, scripts) = (World::load(&crate::game_data("world.json")).unwrap(), Core::source(), Scripts::source());
        let state_of = |rules: Rules, badge: bool, knows: bool| {
            let mut state = State::new(&d, 1, 2);
            state.rules = Some(rules);
            let mut mon = Pokemon::create(&d, &mut state.rng, d.ids["SPECIES_MACHOP"], 30, 31, Some(0), OtId::Player, state.trainer_id).unwrap();
            mon.nickname = Some("SKY".into());
            if knows {
                mon.moves[0] = d.ids["MOVE_STRENGTH"];
            }
            state.party = vec![mon];
            if badge {
                state.events.flag_set(0x820 + crate::field_move::STRENGTH as u16);
            }
            state
        };
        let strong = |state: &State| {
            let mut g = Game::new(&w, "pallet");
            crate::surf::keep(&mut g, &w, &d, state, &|_| true);
            g.strength
        };
        let run = |state: &mut State| {
            let mut vm = Vm::start(&scripts, "EventScript_StrengthBoulder").unwrap();
            let (mut asked, mut effect) = (false, None);
            for _ in 0..50 {
                match vm.run(&scripts, &d, state, 10_000).unwrap() {
                    Step::End => break,
                    Step::Budget => panic!("the script never ended"),
                    Step::Host(Host::Choice(_)) => {
                        asked = true;
                        state.events.var_set(0x800d, 1).unwrap();
                    }
                    Step::Host(Host::DoFieldEffect(n)) => effect = Some((n, vm.field_effect_arguments[0])),
                    Step::Host(_) => {}
                }
            }
            (asked, effect)
        };
        let original = Rules::firered();
        // Original, the badge and a Pokemon that knows it: the question, the effect for slot 0, the flag, and the boulders move.
        let mut state = state_of(original, true, true);
        assert!(!strong(&state), "before the script: the boulders stand");
        assert_eq!(run(&mut state), (true, Some((40, 0))));
        assert!(state.events.flag_get(crate::field_move::FLAG_SYS_USE_STRENGTH) && strong(&state));
        state.events.clear_temp();
        assert!(!strong(&state), "entering a map clears the flag");
        // Original, no badge: the one line, no question, no flag; nobody who knows it: the same.
        for (badge, knows) in [(false, true), (true, false)] {
            let mut state = state_of(original, badge, knows);
            assert_eq!(run(&mut state), (false, None), "badge {badge}, knows {knows}");
            assert!(!state.events.flag_get(crate::field_move::FLAG_SYS_USE_STRENGTH) && !strong(&state));
        }
        // Modern: the badge and the HM, no script run and no flag set: the boulders move.
        let mut modern = state_of(Rules::modern(), true, false);
        assert!(!strong(&modern), "the badge alone is not enough");
        modern.bag.add(&d, &mut modern.events, d.ids["ITEM_HM04"], 1);
        assert!(strong(&modern) && !modern.events.flag_get(crate::field_move::FLAG_SYS_USE_STRENGTH));
    }

    /// A boulder the world's data still names as leaving a cell (a push cut short by a battle) is pushed again: whether it is still
    /// moving is the room's people's to say (Actors::push_boulder refuses one that is), not a stale "leaving" left in the world's data.
    #[test]
    fn a_boulder_with_a_stale_leaving_cell_can_be_pushed_again() {
        let mut w = World::load(&crate::game_data("world.json")).unwrap();
        let m = w.maps.iter_mut().find(|m| m.id == "safari_wardens_house").unwrap();
        let b = m.npcs.iter_mut().find(|n| n.at == Cell(11, 6)).unwrap();
        b.leaving = Some(Cell(12, 6));
        let mut g = Game::new(&w, "safari_wardens_house");
        g.position = Cell(12, 6);
        g.facing = WEST;
        g.strength = true;
        g.tick(&w, Input { direction: Some(WEST), run: false, interact: false });
        assert_eq!(g.pending_push, Some((Cell(11, 6), WEST)));
    }
}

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
/// MB_CAVE_DOOR, the one non-animated door (MetatileBehavior_IsNonAnimDoor): a boulder is not pushed onto it.
const MB_CAVE_DOOR: u16 = 0x60;
/// The sound of the push (SE_M_STRENGTH).
pub const PUSH_SOUND: &str = "SE_M_STRENGTH";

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
        let Some(boulder) = m.npcs.iter().find(|n| n.at == at && n.leaving.is_none() && !n.invisible && n.pushable()) else { return false };
        // The boulder never leaves its map and never goes onto a door of a cave; its own collision (height, terrain, objects) decides the rest.
        let to = at.offset(d);
        if world.destination(&id, to) != Some((id.clone(), to)) || m.behavior(to) == MB_CAVE_DOOR || collision(world, &id, at, boulder.elevation, d) != Collision::None {
            return false;
        }
        self.facing = d;
        self.continuous = false;
        self.pushing = PUSH_FRAMES;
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
        let w = World::load(std::path::Path::new("data/world.json")).unwrap();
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
}

//! WATERFALL without an HM (0.23.0; design FIELD-no-hms.md FH-5, FH-15 to FH-18), Modern only, as SURF and STRENGTH are (surf.rs, strength.rs).
//!
//! FireRed's own lines this stands on (all read at the pinned decomp):
//! - field_control_avatar.c GetInteractedWaterScript: A at a waterfall tile (MB_WATERFALL) gives EventScript_Waterfall when the player holds
//!   FLAG_BADGE07_GET and IsPlayerSurfingNorth (moving north and SURFING), else EventScript_CantUseWaterfall ("A wall of water is crashing
//!   down with a mighty roar."). BADGE07 is the one that FIELD_MOVE_WATERFALL (6) gives in party_menu.c CursorCB_FieldMove
//!   (FLAG_BADGE01_GET + fieldMove): the same flag on the card and at the water. (It is not the RAINBOW BADGE, which is BADGE04's STRENGTH.)
//! - data/scripts/field_moves.inc EventScript_Waterfall: checkpartymove MOVE_WATERFALL (nobody in the team knows it: the wall of water),
//!   then the question and the effect. Under Modern the badge and the HM (field_move::is_on) are what is asked, no question is put (FH-5),
//!   and no Pokemon has to know the move (FH-1): FH-17's Pokemon does it;
//! - party_menu.c SetUpFieldMove_Waterfall: the card's WATERFALL works where the cell ahead is a waterfall and he surfs north;
//! - field_effect.c Task_UseWaterfall (waterfall_0 to _4): the Pokemon comes out and does its move (the field-move scene of field_move.rs),
//!   then the player walks north one tile at the slower walk (GetWalkSlowerMovementAction, 32 frames, held movement, no collision check)
//!   and again while the tile he stands on is a waterfall; on any other tile the effect ends and the controls are free;
//! - field_player_avatar.c 246 (ForcedMovement_PushedSouthByCurrent): a surfer who is on a waterfall otherwise is pushed south at the
//!   current's speed: this is what stops him walking up it with no move (surf.rs current_direction).
//! The surfing state is kept the same way as on any water (surf::keep: a waterfall is surfable), so he stays on his Pokemon all the way up.
use crate::{Cell, Game, Motion, World, MB_WATERFALL, NORTH};

/// GetWalkSlowerMovementAction: 32 frames a tile (the push of a boulder takes the same, strength.rs).
pub const CLIMB_FRAMES: u8 = 32;

/// SetUpFieldMove_Waterfall: the cell ahead is a waterfall and he surfs north (the card's WATERFALL says "Can't use that here." otherwise).
pub fn card(world: &World, game: &Game) -> bool {
    game.surf.is_some() && game.facing == NORTH && game.motion.is_none() && matches!(crate::surf::facing(world, game), Some(crate::surf::Ask::Waterfall))
}

impl Game {
    /// waterfall_3: he walks one tile north onto the waterfall in front of him and keeps climbing (`climbing`) while he stands on one;
    /// false (nothing changes) unless he surfs north with a waterfall ahead.
    pub fn start_waterfall(&mut self, world: &World) -> bool {
        if !card(world, self) {
            return false;
        }
        let Some((target_map, to)) = world.destination(&self.map, self.position.offset(NORTH)) else { return false };
        self.climbing = true;
        self.step_north(target_map, to);
        true
    }

    /// waterfall_4: he has walked a tile; on a waterfall he walks north on (waterfall_3 again), on any other tile (or at the map's edge) the
    /// climb is over and the controls are free. True when a step began.
    pub fn climb_step(&mut self, world: &World) -> bool {
        if self.motion.is_some() {
            return false;
        }
        let ahead = world.destination(&self.map, self.position.offset(NORTH));
        match ahead.filter(|_| world.map(&self.map).behavior(self.position) == MB_WATERFALL) {
            Some((target_map, to)) => {
                self.step_north(target_map, to);
                true
            }
            None => {
                self.climbing = false;
                false
            }
        }
    }

    fn step_north(&mut self, target_map: String, to: Cell) {
        self.facing = NORTH;
        self.continuous = true;
        self.motion = Some(Motion { from: self.position, to, target_map, ticks: 0, duration: CLIMB_FRAMES, jump: false });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::surf::{Ask, Surfer};
    use crate::{Input, SOUTH};

    fn world() -> World {
        World::load(std::path::Path::new("data/world.json")).unwrap()
    }
    /// A surfer at Cape Brink's waterfall (three cells tall at 11 to 13, 23 to 25), on the water below it.
    fn at_the_foot(w: &World) -> Game {
        let mut g = Game::new(w, "cape_brink");
        g.position = Cell(12, 26);
        g.elevation = w.map("cape_brink").elevation(g.position);
        g.facing = NORTH;
        g.surf = Some(Surfer { species: 131, slot: crate::field_move::LENT_SLOT as u8, pid: 0 });
        g
    }

    /// GetInteractedWaterScript through the player's own key, then Task_UseWaterfall: A at the waterfall asks the field (a surfer moving
    /// north: the waterfall; on foot or any other way: the wall of water); once the field answers he climbs the three waterfall tiles at
    /// the slower walk and stops on the water above, with the controls free again.
    #[test]
    fn a_at_the_waterfall_and_the_climb_to_the_water_above() {
        let w = world();
        let mut g = at_the_foot(&w);
        g.tick(&w, Input { direction: None, run: false, interact: true });
        assert_eq!(g.pending_surf, Some(Ask::Waterfall), "A at the waterfall asks the field");
        // Not surfing north: the wall of water.
        let mut on_foot = at_the_foot(&w);
        on_foot.surf = None;
        on_foot.tick(&w, Input { direction: None, run: false, interact: true });
        assert_eq!(on_foot.pending_surf, Some(Ask::WallOfWater));
        assert!(!on_foot.start_waterfall(&w) && !on_foot.climbing, "nothing to climb with");
        assert!(g.start_waterfall(&w));
        let mut frames = 0;
        while g.busy() || g.climbing {
            g.tick(&w, Input::default());
            frames += 1;
            assert!(frames < 400, "the climb ends");
        }
        assert_eq!(g.position, Cell(12, 22), "the first tile that is no waterfall");
        assert!((4 * usize::from(CLIMB_FRAMES)..=4 * usize::from(CLIMB_FRAMES) + 8).contains(&frames), "four tiles at the slower walk: {frames} frames");
        assert!(g.surf.is_some() && !g.climbing);
    }

    /// ForcedMovement_PushedSouthByCurrent: a surfer who comes onto the waterfall with no climb is pushed back south, one tile.
    #[test]
    fn a_surfer_on_the_waterfall_is_pushed_back_south() {
        let w = world();
        let mut g = at_the_foot(&w);
        g.position = Cell(12, 25);
        g.facing = NORTH;
        g.tick(&w, Input::default());
        assert_eq!(g.motion.as_ref().map(|m| (m.to, m.duration)), Some((Cell(12, 26), crate::surf::CURRENT_TICKS)));
        assert_eq!(g.facing, SOUTH);
    }
    /// FireRed original: A at a waterfall runs FireRed's own script (EventScript_Waterfall) with the player's party: the Pokemon that knows
    /// WATERFALL is asked about (its slot is the effect's argument, its nickname is in the question's line), and a yes starts
    /// FLDEFF_USE_WATERFALL (43), the effect the climb follows; a party where nobody knows it gets the wall of water and no effect.
    #[test]
    fn firered_s_own_script_asks_the_party_s_waterfall_pokemon_and_starts_the_effect() {
        use crate::field::{Data as Scripts, Host, Step, Vm};
        let (scripts, core) = (Scripts::source(), crate::core::Data::source());
        let run = |knows: bool| {
            let mut state = crate::core::State::new(&core, 1, 2);
            state.rules = Some(crate::core::Rules::firered());
            let mut mon = crate::core::Pokemon::create(&core, &mut state.rng, core.ids["SPECIES_GYARADOS"], 30, 31, Some(0), crate::core::OtId::Player, state.trainer_id).unwrap();
            mon.nickname = Some("SKY".into());
            if knows {
                mon.moves[0] = core.ids["MOVE_WATERFALL"];
            }
            state.party = vec![mon];
            let mut vm = Vm::start(&scripts, crate::surf::WATERFALL_SCRIPT).unwrap();
            let (mut asked, mut effect, mut lines) = (false, None, vec![]);
            for _ in 0..50 {
                match vm.run(&scripts, &core, &mut state, 10_000).unwrap() {
                    Step::End => break,
                    Step::Budget => panic!("the script never ended"),
                    Step::Host(Host::Message(address)) => lines.push(scripts.text(address).unwrap().to_string()),
                    Step::Host(Host::Choice(_)) => {
                        asked = true;
                        state.events.var_set(0x800d, 1).unwrap();
                    }
                    Step::Host(Host::DoFieldEffect(n)) => effect = Some((n, vm.field_effect_arguments[0])),
                    Step::Host(_) => {}
                }
            }
            (asked, effect, lines, vm.strings[0].clone())
        };
        let (asked, effect, lines, nickname) = run(true);
        assert!(asked && effect == Some((43, 0)) && nickname == "SKY", "{asked} {effect:?} {nickname}");
        assert!(lines.iter().any(|l| l.contains("Would you like to use WATERFALL?")), "{lines:?}");
        let (asked, effect, lines, _) = run(false);
        assert!(!asked && effect.is_none() && lines.iter().any(|l| l.contains("wall of water")), "{lines:?}");
    }
}

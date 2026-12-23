//! SURF without an HM (0.17.0; design FIELD-no-hms.md FH-5, FH-15 to FH-18 and RIDING-pokemon-you-can-ride.md RD-8), Modern only.
//!
//! FireRed's own lines this stands on (all read at the pinned decomp):
//! - field_control_avatar.c GetInteractedWaterScript: A at fast water (MB_FAST_WATER) says EventScript_CurrentTooFast; A at water the
//!   player faces, with the SOUL BADGE, starts the surf. Under Modern the badge and the HM (field_move::is_on) are what is asked, no
//!   question is put (FH-5), and no Pokemon has to know SURF (FH-1): FH-17's Pokemon carries him;
//! - field_player_avatar.c IsPlayerFacingSurfableFishableWater: the cell ahead is water that the player's height cannot walk on
//!   (COLLISION_ELEVATION_MISMATCH) while he stands at height 3, on land;
//! - field_effect.c UseSurfEffect_1 to _5: the Pokemon comes out and does its move (the field-move scene of field_move.rs), then he
//!   jumps one tile onto the water (a normal jump, 16 frames) and the avatar is SURFING;
//! - field_player_avatar.c PlayerNotOnBikeMoving: a surfing player moves with PlayerWalkFast, "the same speed as running" (eight ticks a
//!   tile), whatever B says;
//! - CheckForObjectEventCollision and CanStopSurfing: a surfing player who walks at land of height 3 with no object on it jumps one
//!   tile onto it and is on foot (CreateStopSurfingTask): walking onto land takes him off, one press (FH-5);
//! - overworld.c GetAdjustedInitialTransitionFlags: a player who comes into a map standing on surfable water is surfing; so a save made on
//!   the water, or a way in that ends on it, puts him on the water again with FH-17's Pokemon (`keep`).
//! - The Surf song (MUS_SURF, music.rs surfing_theme) while on the water, the map's own back on land; water currents (0x50 to 0x53)
//!   carry a surfer four frames a tile (Game::spin_step), until a wall or a person ends it, as FireRed's forced movement does.
//! The surf blob does NOT bob in FireRed: its bob direction is only ever set to 0 (field_effect_helpers.c CreateBobbingEffect: "the
//! surf blob sprite never bobs since sBobDirection will always be 0"), so there is nothing to build there. Fast water (MB 0x11) only
//! refuses, as FireRed's script does; no imported map has a current tile yet, so the test builds its own room.
use crate::core::{Data, Pokemon, State};
use crate::field_move::{self, Doer, LENT_SLOT, SURF};
use crate::{collision, surfable_behavior, Cell, Collision, Game, Map, Motion, World};

/// FLAG_SYS_CRUISE_MODE (flags.h: SYS_FLAGS + 0x2): on the cruise a player who comes in is on foot (GetAdjustedInitialTransitionFlags).
pub const FLAG_SYS_CRUISE_MODE: u16 = 0x802;
/// PlayerWalkFast (MOVE_SPEED_FAST_1), the run's own speed: eight ticks a tile.
pub const TICKS_PER_TILE: u8 = 8;
/// The jump onto the water and onto the land (MovementAction_JumpSpecial*: JUMP_DISTANCE_NORMAL, 16 frames, event_object_movement.c 9091).
pub const JUMP_FRAMES: u8 = 16;
/// MB_FAST_WATER (metatile_behaviors.h): the current that is too fast to surf on.
pub const MB_FAST_WATER: u16 = 0x11;
/// MB_EASTWARD_CURRENT .. MB_SOUTHWARD_CURRENT (metatile_behaviors.h 0x50 to 0x53): water that pushes a surfer the way it points.
pub fn current_direction(behavior: u16) -> Option<Cell> {
    match behavior {
        // ForcedMovement_PushedSouthByCurrent (field_player_avatar.c 246): MB_WATERFALL pushes a surfer who stands on it back south at the
        // same speed, unless he is climbing it (Game::climbing, waterfall.rs).
        crate::MB_WATERFALL => Some(crate::SOUTH),
        0x50 => Some(crate::EAST),
        0x51 => Some(crate::WEST),
        0x52 => Some(crate::NORTH),
        0x53 => Some(crate::SOUTH),
        _ => None,
    }
}
/// PlayerRideWaterCurrent: MOVE_SPEED_FAST_2, four frames a tile.
pub const CURRENT_TICKS: u8 = 4;
/// The height of FireRed's land a player walks on (CanStopSurfing: `MapGridGetElevationAt(x, y) == 3`; IsPlayerFacingSurfableFishableWater).
pub const LAND: u8 = 3;
/// FireRed's own script for a waterfall that cannot be used (data/scripts/field_moves.inc).
pub const CANT_USE_WATERFALL: &str = "EventScript_CantUseWaterfall";
/// GetInteractedWaterScript's script for a waterfall, FLAG_BADGE07_GET held and the player surfing north (FireRed original).
pub const WATERFALL_SCRIPT: &str = "EventScript_Waterfall";
/// FireRed's own script for fast water (data/scripts/surf.inc).
pub const CURRENT_TOO_FAST: &str = "EventScript_CurrentTooFast";

/// The Pokemon that carries the player on the water (RD-8): a party Pokemon by its slot and personality, or the technique's lent default
/// (slot LENT_SLOT, FH-18), which is in no party.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Surfer {
    pub species: u16,
    pub slot: u8,
    pub pid: u32,
}

impl Surfer {
    /// The one that FH-17 found.
    pub fn of(who: Doer, party: &[Pokemon]) -> Option<Self> {
        match who {
            Doer::Team(slot) => party.get(slot).map(|m| Surfer { species: m.species, slot: u8::try_from(slot).unwrap_or(u8::MAX), pid: m.personality }),
            Doer::Lent(species) => Some(Surfer { species, slot: LENT_SLOT as u8, pid: 0 }),
        }
    }
    /// A lent one: nobody's, never in the team.
    pub fn is_lent(self) -> bool {
        usize::from(self.slot) == LENT_SLOT
    }
    /// He is still on this one: the Pokemon in that slot is the same and has not fainted (a lent one is always there).
    pub fn still(self, party: &[Pokemon]) -> bool {
        self.is_lent() || party.get(usize::from(self.slot)).is_some_and(|m| m.species == self.species && m.personality == self.pid && m.hp > 0)
    }
}

/// What A at water finds (GetInteractedWaterScript).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ask {
    /// Water to surf on from the land.
    Surf,
    /// Fast water: FireRed says the current is too fast.
    TooFast,
    /// A waterfall, faced by a surfer who moves north (IsPlayerSurfingNorth): EventScript_Waterfall's own case.
    Waterfall,
    /// A waterfall faced any other way (EventScript_CantUseWaterfall: "A wall of water is crashing down with a mighty roar.").
    WallOfWater,
}

/// FireRed's own script for water to surf on (data/scripts/surf.inc): the question, the Pokemon's own SURF, the effect.
pub const USE_SURF_SCRIPT: &str = "EventScript_UseSurf";

/// FireRed original (the HMs are kept): the script GetInteractedWaterScript answers A at water with, if any. Fast water, with a Pokemon in
/// the party that knows SURF: the current is too fast. Water to surf on, with FLAG_BADGE05_GET (the SOULBADGE) and a Pokemon that knows
/// SURF: EventScript_UseSurf (it asks, and its effect is the jump). Under Modern, and with neither, nothing here: Modern's techniques
/// are the field's (surf_field.rs), and the player is told nothing by FireRed's code.
pub fn original_script(data: &Data, state: &State, ask: Ask) -> Option<&'static str> {
    if state.rules().no_hms() || !field_move::party_knows(data, state, SURF) {
        return None;
    }
    match ask {
        Ask::TooFast => Some(CURRENT_TOO_FAST),
        Ask::Surf => (!field_move::badge_missing(state, SURF)).then_some(USE_SURF_SCRIPT),
        // A waterfall is answered by the field before this (surf_field.rs).
        Ask::Waterfall | Ask::WallOfWater => None,
    }
}

/// What the cell the player faces holds for him (GetInteractedWaterScript, IsPlayerFacingSurfableFishableWater): fast water first, then
/// water the land-walking player cannot step on. Nobody stands on the cell (he is never put down on a person).
pub fn facing(world: &World, game: &Game) -> Option<Ask> {
    let (id, ahead) = world.destination(&game.map, game.position.offset(game.facing))?;
    let m = world.map(&id);
    if m.behavior(ahead) == MB_FAST_WATER {
        return Some(Ask::TooFast);
    }
    // GetInteractedWaterScript's last case: the waterfall (FLAG_BADGE07_GET and the surfer's own direction are the field's to ask).
    if m.behavior(ahead) == crate::MB_WATERFALL {
        return Some(if game.surf.is_some() && game.facing == crate::NORTH { Ask::Waterfall } else { Ask::WallOfWater });
    }
    let on_land = game.surf.is_none() && game.elevation == LAND && collision(world, &game.map, game.position, game.collision_elevation(world), game.facing) == Collision::Elevation;
    (on_land && low_bank((world.map(&game.map), game.position), (m, ahead)) && m.water(ahead) && !m.npcs.iter().any(|n| n.claims(ahead))).then_some(Ask::Surf)
}

/// The most a made zone's bank may stand over the water one surfs on from it, or lands from, in tiles (FireRed's cliffs are solid; the
/// made ground keeps its height, and the Cycling Road's deck stands a little over a metre above its sea).
const BANK_MOST: f32 = 1.0;
/// `land` is a bank of `water`: every place of world.json's is (it has no heights).
fn low_bank(land: (&Map, Cell), water: (&Map, Cell)) -> bool {
    let height = |(m, c): (&Map, Cell)| m.heights.get(c.1 as usize * m.width() + c.0 as usize).copied();
    height(land).zip(height(water)).is_none_or(|(land, water)| land - water <= BANK_MOST + 1000.)
}

/// party_menu.c DisplayCantUseSurfMessage's lines.
pub const ALREADY_SURFING: &str = "You're already SURFING.";
pub const CURRENT_IS_TOO_FAST: &str = "The current is much too fast!";
pub const ENJOY_CYCLING: &str = "Let's enjoy cycling!";
pub const CANT_SURF_HERE: &str = "No SURFING here!";

/// SetUpFieldMove_Surf and DisplayCantUseSurfMessage: the card's SURF works where he faces water to surf on; else FireRed's line for why
/// not (already surfing, fast water, the Cycling Road's two routes, anywhere else).
pub fn card(world: &World, game: &Game) -> Result<(), &'static str> {
    if game.surf.is_some() {
        return Err(ALREADY_SURFING);
    }
    match facing(world, game) {
        Some(Ask::Surf) => Ok(()),
        Some(Ask::TooFast) => Err(CURRENT_IS_TOO_FAST),
        None | Some(Ask::Waterfall | Ask::WallOfWater) if matches!(game.map.as_str(), "route17" | "route18") => Err(ENJOY_CYCLING),
        _ => Err(CANT_SURF_HERE),
    }
}

impl Game {
    /// UseSurfEffect_4: he jumps one tile onto the water the Pokemon `who` carries him on; false (nothing changes) unless that water is
    /// in front of him. The bicycle is put down (the avatar's state is replaced, SetPlayerAvatarStateMask).
    pub fn start_surf(&mut self, world: &World, who: Surfer) -> bool {
        if self.motion.is_some() || facing(world, self) != Some(Ask::Surf) {
            return false;
        }
        let Some((target_map, to)) = world.destination(&self.map, self.position.offset(self.facing)) else { return false };
        self.mount = None;
        self.surf = Some(who);
        self.continuous = false;
        self.motion = Some(Motion { from: self.position, to, target_map, ticks: 0, duration: JUMP_FRAMES, jump: true });
        true
    }

    /// CanStopSurfing and CreateStopSurfingTask: a surfing player who walks at land of height 3 with no object on it jumps onto it and is on
    /// foot. False (nothing changes) when he does not surf, or what is ahead is not that land.
    pub fn stop_surfing(&mut self, world: &World, d: Cell) -> bool {
        if self.surf.is_none() || self.motion.is_some() || collision(world, &self.map, self.position, self.collision_elevation(world), d) != Collision::Elevation {
            return false;
        }
        let Some((target_map, to)) = world.destination(&self.map, self.position.offset(d)) else { return false };
        let m = world.map(&target_map);
        // GetObjectEventIdByPosition(x, y, 3): an object of height 0 or 3 on it keeps him on the water.
        if m.elevation(to) != LAND || !low_bank((m, to), (world.map(&self.map), self.position)) || m.npcs.iter().any(|n| n.claims(to) && (n.elevation == 0 || n.elevation == LAND)) {
            return false;
        }
        self.surf = None;
        self.facing = d;
        self.continuous = false;
        self.motion = Some(Motion { from: self.position, to, target_map, ticks: 0, duration: JUMP_FRAMES, jump: true });
        true
    }

    /// A at the water he faces (the free controller and the grid's interact both end here): what FireRed's script would be asked, for the
    /// field to answer by its rules (field_screen.rs).
    pub fn interact_water(&mut self, world: &World) {
        if self.busy() || self.dialogue.is_some() {
            return;
        }
        self.pending_surf = facing(world, self);
    }
}

/// Every frame: the mirror of what the technique rules say (STRENGTH on or off), and the avatar's state kept as FireRed keeps it
/// (GetAdjustedInitialTransitionFlags): on surfable water at a height of the water he is surfing, with FH-17's Pokemon (`fit`: a kind
/// whose made model can carry him); on anything else he is not. A surfer who fainted, left or was moved is replaced the same way, so he
/// is never left on water without a Pokemon under him (RD-12) and never on land on one. While a jump is under way nothing changes.
pub fn keep(game: &mut Game, world: &World, data: &Data, state: &State, fit: &dyn Fn(u16) -> bool) {
    // Modern: the technique is on. FireRed original: boulders move once FireRed's own script has set FLAG_SYS_USE_STRENGTH (TryPushBoulder
    // reads only that flag; the map's entry clears it, core.rs clear_temp).
    game.strength = field_move::is_on(data, state, field_move::STRENGTH) || (!state.rules().no_hms() && state.events.flag_get(field_move::FLAG_SYS_USE_STRENGTH));
    // GetAdjustedInitialTransitionFlags (overworld.c) is FireRed's own rule, under both presets: a player who comes into a map standing on
    // surfable water is surfing (a way in that ends on the water, a save made on it, the map tour's spawn on Routes 19 and 21). Under FireRed
    // original FireRed draws the surf blob; here the party's knower of SURF carries him, else the technique's lent Pokemon (field_move::pick).
    if game.motion.is_some() {
        return;
    }
    let here = world.map(&game.map);
    let wet = surfable_behavior(here.behavior(game.position)) || here.water_door(game.position);
    // GetAdjustedInitialTransitionFlags' first cases: in cruise mode (FLAG_SYS_CRUISE_MODE, SYS_FLAGS + 0x2) on a map whose type is not MAP_TYPE_INDOOR (overworld.c 880: the map's type, not the drawn-indoor flag the scenery option flips) he is on foot;
    // on the Seafoam Islands' B3F and B4F surfable water (MetatileBehavior_IsSurfableInSeafoamIslands, overworld.c 898-908) he comes in on
    // foot, and only a fall onto it puts him on the water (FallWarpEffect_7 (field_effect.c 1283-1287, run by FieldCB_FallWarpExit, 1155): field_screen.rs).
    let on_foot_there = (state.events.flag_get(FLAG_SYS_CRUISE_MODE) && world.map(&game.map).map_type != "MAP_TYPE_INDOOR")
        // A made floor (it has heights of its own) has Let's Go's ways in, which end on the water itself (D-1543).
        || (here.heights.is_empty() && matches!(game.map.as_str(), "seafoam_islands_b3f" | "seafoam_islands_b4f"));
    let carrier = || field_move::pick(data, state, SURF, None, &|m| fit(m.species)).and_then(|who| Surfer::of(who, &state.party));
    match (game.surf, wet) {
        (Some(s), true) if !s.still(&state.party) => game.surf = carrier(),
        // FL-4: a low flyer skimming the water is still the flyer, never the swimmer.
        (None, true) if !on_foot_there && game.elevation != LAND && !game.mount.is_some_and(|m| crate::flight::is_flyer(m.species)) => {
            game.surf = carrier();
            game.mount = None;
        }
        (Some(_), false) => game.surf = None,
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Game, Input, NORTH, SOUTH};
    use crate::core::Rules;

    fn world() -> World {
        World::load(&crate::game_data("world.json")).unwrap()
    }
    /// A save that holds SURF's badge and HM.
    fn holding(data: &Data, rules: Rules) -> State {
        let mut state = State::new(data, 1, 2);
        state.rules = Some(rules);
        state.events.flag_set(0x820 + SURF as u16);
        state.bag.add(data, &mut state.events, data.ids["ITEM_HM03"], 1);
        state
    }
    /// One press of `d`: held until his step begins (a turn in place first, for a new direction), let go, and over when the step ends
    /// (Game::step_ended_at); a step refused ends nothing and the press runs out.
    fn press(g: &mut Game, w: &World, d: Cell) {
        let ended = g.step_ended_at;
        for _ in 0..60 {
            let held = g.motion.is_none();
            g.tick(w, Input { direction: held.then_some(d), run: false, interact: false });
            if g.step_ended_at != ended {
                break;
            }
        }
    }

    /// FH-5, RD-8 through the player's own keys: A at Pallet's pond asks the field for the surf (one press, no question); once it is
    /// answered he is on the water on FH-17's Pokemon at the run's speed; walking at the land takes him off, one press.
    #[test]
    fn a_at_the_water_puts_him_on_it_and_walking_onto_land_takes_him_off() {
        let (w, d) = (world(), Data::source());
        let state = holding(&d, Rules::modern());
        let mut g = Game::new(&w, "pallet");
        g.position = Cell(8, 16);
        g.facing = SOUTH;
        g.tick(&w, Input { direction: None, run: false, interact: true });
        assert_eq!(g.pending_surf, Some(Ask::Surf), "A at the water asks the field");
        let who = Surfer::of(field_move::pick(&d, &state, SURF, None, &|_| true).unwrap(), &state.party).unwrap();
        assert!(g.start_surf(&w, who));
        for _ in 0..JUMP_FRAMES + 1 {
            g.tick(&w, Input::default());
        }
        assert_eq!((g.position, g.surf), (Cell(8, 17), Some(who)));
        // On the water he moves at the run's speed, whatever B says.
        g.tick(&w, Input { direction: Some(SOUTH), run: false, interact: false });
        assert_eq!(g.motion.as_ref().map(|m| m.duration), Some(TICKS_PER_TILE));
        while g.busy() {
            g.tick(&w, Input::default());
        }
        assert_eq!(g.position, Cell(8, 18));
        // Back to the shore: the jump onto the land and he is on foot.
        press(&mut g, &w, NORTH);
        assert_eq!(g.position, Cell(8, 17));
        press(&mut g, &w, NORTH);
        assert_eq!((g.position, g.surf), (Cell(8, 16), None));
        // On foot again, the land ahead is no water to surf on.
        assert_eq!(facing(&w, &g), None, "land ahead of a land-walker is no water to surf on");
    }

    /// FH-15 and FH-17: the avatar on water is surfing with the technique's Pokemon (a save made on the water), on land it is not; and a
    /// surfer who fainted is replaced, never left without one.
    #[test]
    fn the_avatar_is_surfing_on_water_and_not_on_land() {
        let (w, d) = (world(), Data::source());
        let state = holding(&d, Rules::modern());
        let mut g = Game::new(&w, "pallet");
        g.position = Cell(8, 18);
        g.elevation = w.map("pallet").elevation(Cell(8, 18));
        keep(&mut g, &w, &d, &state, &|_| true);
        let lent = g.surf.expect("on the water he surfs");
        assert!(lent.is_lent() && lent.species == d.ids["SPECIES_LAPRAS"]);
        g.position = Cell(8, 16);
        keep(&mut g, &w, &d, &state, &|_| true);
        assert_eq!(g.surf, None);
    }

    /// D-1543: Let's Go's doors on the Seafoam Islands' lowest floor arrive on water: one arrives surfing. FireRed's rule that he comes
    /// in on foot there is for its own cells, where the way in ends on land.
    #[test]
    fn he_arrives_surfing_on_the_water_of_seafoams_lowest_made_floor() {
        use crate::world_zone::{PlaceSource, Zone, ZonePlaces};
        let floor = "seafoam_islands_b4f";
        let zone = Zone { zone: floor.into(), kind: "cave".into(), cells: vec![".~".into()], heights: vec![vec![0, 0]], ..Default::default() };
        let w = ZonePlaces(vec![zone]).world(&|_, _| true).unwrap();
        let d = Data::source();
        let state = holding(&d, Rules::modern());
        let mut g = Game::new(&w, floor);
        g.position = Cell(1, 0);
        g.elevation = w.map(floor).elevation(Cell(1, 0));
        keep(&mut g, &w, &d, &state, &|_| true);
        assert!(g.surf.is_some(), "on the water he surfs");
    }

    /// FH-14: under FireRed original the techniques stay the HMs' (no STRENGTH, SURF not on); but FireRed's own arrival rule
    /// (GetAdjustedInitialTransitionFlags) holds there too: on the water he is surfing, on land he is not (stills-13: the tour's spawn on
    /// Route 19's sea, MB_OCEAN_WATER at elevation 1, stood him upright on the water).
    #[test]
    fn under_firered_original_the_techniques_stay_off_and_he_surfs_where_he_arrives_on_water() {
        let (w, d) = (world(), Data::source());
        let state = holding(&d, Rules::firered());
        let mut g = Game::new(&w, "pallet");
        g.position = Cell(8, 18);
        g.elevation = w.map("pallet").elevation(Cell(8, 18));
        keep(&mut g, &w, &d, &state, &|_| true);
        assert!(g.surf.is_some_and(|s| s.is_lent() && s.species == d.ids["SPECIES_LAPRAS"]) && !g.strength, "{:?}", g.surf);
        assert!(!field_move::is_on(&d, &state, SURF) && !field_move::is_on(&d, &state, field_move::STRENGTH));
        g.position = Cell(8, 16);
        keep(&mut g, &w, &d, &state, &|_| true);
        assert_eq!(g.surf, None, "on land he is not");
        // A cell of Route 19's sea (the map's spawn is a computed cell, D-1026, not necessarily water), with its elevation.
        let mut g = Game::new(&w, "route19");
        let m = w.map("route19");
        g.position = (0..m.tiles.len() as i32)
            .flat_map(|z| (0..m.tiles[0].len() as i32).map(move |x| Cell(x, z)))
            .find(|c| crate::surfable_behavior(m.behavior(*c)))
            .expect("Route 19 has sea");
        g.update_elevation(&w);
        keep(&mut g, &w, &d, &state, &|_| true);
        assert!(g.surf.is_some_and(|s| s.is_lent() && s.species == d.ids["SPECIES_LAPRAS"]), "he arrives on Route 19's sea surfing: {:?}", g.surf);
    }

    /// GetAdjustedInitialTransitionFlags' exceptions: on the Seafoam Islands' B3F and B4F surfable water he comes in on foot (overworld.c
    /// 884-885, 898-908), and in cruise mode (FLAG_SYS_CRUISE_MODE) outside a room on foot too; a surfer already on that water stays on it.
    #[test]
    fn on_seafoam_b3f_and_b4f_water_and_in_cruise_mode_he_comes_in_on_foot() {
        let (w, d) = (world(), Data::source());
        for rules in [Rules::firered(), Rules::modern()] {
            let state = holding(&d, rules);
            for map in ["seafoam_islands_b3f", "seafoam_islands_b4f"] {
                let m = w.map(map);
                let water = (0..m.tiles.len() as i32)
                    .flat_map(|z| (0..m.tiles[0].len() as i32).map(move |x| Cell(x, z)))
                    .find(|c| crate::surfable_behavior(m.behavior(*c)))
                    .expect("the floor has water");
                let mut g = Game::new(&w, map);
                g.position = water;
                g.elevation = m.elevation(water);
                keep(&mut g, &w, &d, &state, &|_| true);
                assert_eq!(g.surf, None, "{map} {water:?}: he comes in on foot");
                g.surf = Surfer::of(field_move::Doer::Lent(d.ids["SPECIES_LAPRAS"]), &state.party);
                keep(&mut g, &w, &d, &state, &|_| true);
                assert!(g.surf.is_some(), "{map}: a surfer on it stays on it");
            }
            let mut cruise = holding(&d, rules);
            cruise.events.flag_set(FLAG_SYS_CRUISE_MODE);
            let mut g = Game::new(&w, "route19");
            keep(&mut g, &w, &d, &cruise, &|_| true);
            assert_eq!(g.surf, None, "in cruise mode he comes in on foot");
        }
    }

    /// GetAdjustedInitialTransitionFlags (overworld.c 880): cruise mode puts him on foot when the map's TYPE is not MAP_TYPE_INDOOR. The
    /// map's `indoor` flag is only how it is drawn (the scenery option flips it), so it does not decide.
    #[test]
    fn cruise_mode_reads_the_map_type_and_not_the_drawn_indoor_flag() {
        let (mut w, d) = (world(), Data::source());
        let mut cruise = holding(&d, Rules::modern());
        cruise.events.flag_set(FLAG_SYS_CRUISE_MODE);
        let at = w.maps.iter().position(|m| m.id == "route19").unwrap();
        let water = {
            let m = &w.maps[at];
            (0..m.tiles.len() as i32)
                .flat_map(|z| (0..m.tiles[0].len() as i32).map(move |x| Cell(x, z)))
                .find(|c| crate::surfable_behavior(m.behavior(*c)))
                .expect("Route 19 has water")
        };
        for (map_type, indoor, on_foot) in [("MAP_TYPE_OCEAN_ROUTE", true, true), ("MAP_TYPE_INDOOR", false, false)] {
            w.maps[at].map_type = map_type.into();
            w.maps[at].indoor = indoor;
            let mut g = Game::new(&w, "route19");
            g.position = water;
            g.elevation = w.map("route19").elevation(water);
            keep(&mut g, &w, &d, &cruise, &|_| true);
            assert_eq!(g.surf.is_none(), on_foot, "{map_type} drawn indoor {indoor}: on foot {on_foot}");
        }
    }

    /// ForcedMovement_PushedEastByCurrent: a surfer who comes onto an eastward current is carried on at four frames a tile with no key
    /// held, until the land ahead ends it (no imported map has a current yet: Pallet's pond is made one along its middle row).
    #[test]
    fn a_current_carries_a_surfer_until_the_land_stops_him() {
        let (mut w, d) = (world(), Data::source());
        let state = holding(&d, Rules::modern());
        let m = w.maps.iter_mut().find(|m| m.id == "pallet").unwrap();
        let width = m.width();
        for x in 7..=10 {
            m.behaviors[18 * width + x] = 0x50;
        }
        let mut g = Game::new(&w, "pallet");
        g.position = Cell(8, 16);
        g.facing = SOUTH;
        let who = Surfer::of(field_move::pick(&d, &state, SURF, None, &|_| true).unwrap(), &state.party).unwrap();
        assert!(g.start_surf(&w, who));
        for _ in 0..JUMP_FRAMES {
            g.tick(&w, Input::default());
        }
        assert_eq!(g.position, Cell(8, 17));
        press(&mut g, &w, SOUTH);
        assert_eq!(g.position, Cell(8, 18), "onto the current by his own key");
        g.tick(&w, Input::default());
        assert_eq!(g.motion.as_ref().map(|m| (m.duration, m.to)), Some((CURRENT_TICKS, Cell(9, 18))), "pushed east, no key held");
        for _ in 0..40 {
            g.tick(&w, Input::default());
        }
        assert_eq!((g.position, g.surf.is_some()), (Cell(10, 18), true), "the land ahead ends it");
    }
    /// The preset decides who answers A at water. FireRed original (the HMs are kept): with the SOULBADGE and a party Pokemon that knows
    /// SURF, GetInteractedWaterScript answers with EventScript_UseSurf, which run on the runner asks FireRed's question with that Pokemon's
    /// nickname, and its yes is FLDEFF_USE_SURF for that party slot; fast water answers the current's script; no badge or nobody who knows
    /// it, nothing. Modern: this function says nothing, whatever is held (the technique is the field's, one press, FH-5).
    #[test]
    fn under_firered_original_the_water_asks_through_eventscript_usesurf_and_under_modern_it_does_not() {
        use crate::field::{Data as Scripts, Host, Step, Vm};
        let d = Data::source();
        let scripts = Scripts::source();
        let knowing = |rules: Rules, badge: bool, knows: bool| {
            let mut state = State::new(&d, 1, 2);
            state.rules = Some(rules);
            let mut mon = Pokemon::create(&d, &mut state.rng, d.ids["SPECIES_LAPRAS"], 30, 31, Some(0), crate::core::OtId::Player, state.trainer_id).unwrap();
            mon.nickname = Some("SKY".into());
            if knows {
                mon.moves[0] = d.ids["MOVE_SURF"];
            }
            state.party = vec![mon];
            if badge {
                state.events.flag_set(0x820 + SURF as u16);
            }
            state
        };
        let original = Rules::firered();
        assert_eq!(original_script(&d, &knowing(original, true, true), Ask::Surf), Some(USE_SURF_SCRIPT));
        assert_eq!(original_script(&d, &knowing(original, true, true), Ask::TooFast), Some(CURRENT_TOO_FAST));
        assert_eq!(original_script(&d, &knowing(original, false, true), Ask::Surf), None, "no SOULBADGE");
        assert_eq!(original_script(&d, &knowing(original, true, false), Ask::Surf), None, "nobody knows SURF");
        let mut modern = knowing(Rules::modern(), true, true);
        modern.bag.add(&d, &mut modern.events, d.ids["ITEM_HM03"], 1);
        assert_eq!(original_script(&d, &modern, Ask::Surf), None, "Modern: no script, the technique answers");
        assert!(field_move::is_on(&d, &modern, SURF));
        // The script itself, on the runner: the question and the Pokemon's name, then the effect for its party slot.
        let mut state = knowing(original, true, true);
        let mut vm = Vm::start(&scripts, USE_SURF_SCRIPT).unwrap();
        let (mut asked, mut effect, mut lines) = (false, None, vec![]);
        for _ in 0..50 {
            match vm.run(&scripts, &d, &mut state, 10_000).unwrap() {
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
        assert!(asked && effect == Some((9, 0)) && vm.strings[0] == "SKY", "{asked} {effect:?}");
        assert!(lines.iter().any(|l| l.contains("Would you like to SURF?")) && lines.iter().any(|l| l.contains("used SURF!")), "{lines:?}");
        // Nobody knows it: FireRed's script ends with no question and no effect (it may still release the player first).
        let mut state = knowing(original, true, false);
        let mut vm = Vm::start(&scripts, USE_SURF_SCRIPT).unwrap();
        let mut ended = false;
        for _ in 0..50 {
            match vm.run(&scripts, &d, &mut state, 10_000).unwrap() {
                Step::End => {
                    ended = true;
                    break;
                }
                Step::Budget => panic!("the script never ended"),
                Step::Host(Host::Choice(_)) => panic!("asked with nobody who knows SURF"),
                Step::Host(Host::DoFieldEffect(n)) => panic!("effect {n} with nobody who knows SURF"),
                Step::Host(_) => {}
            }
        }
        assert!(ended, "the script ends");
    }

}

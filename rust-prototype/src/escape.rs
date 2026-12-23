//! The ESCAPE ROPE's effect (BL-3258): out of a cave to the place FireRed calls the escape warp. Rules only: the game shows the
//! lines, the spin, the lift and the warp (escape_scene.rs). One effect behind two ways in: [`use_rope`] is the item; [`dig`] is the
//! move, for the field-moves piece to call as one row of its table (DIG has no way for the player yet).
//!
//! Source (pokefirered at the pin): item_use.c ItemUseOutOfBattle_EscapeRope and CanUseEscapeRopeOnCurrMap (615-640),
//! RemoveUsedItem (573; the line is gText_PlayerUsedVar2, strings.c 197); fldeff_dig.c SetUpFieldMove_Dig (12-21);
//! field_effect.c StartEscapeRopeFieldEffect, Task_EscapeRopeWarpOut and Task_EscapeRopeWarpIn (2086-2330); overworld.c
//! UpdateEscapeWarp (639-649), SetEscapeWarp, SetWarpDestinationToEscapeWarp, Overworld_ResetStateAfterDigEscRope;
//! field_control_avatar.c 980 (UpdateEscapeWarp at every map warp); global.fieldmap.h allowEscaping.
//!
//! The destination is the ESCAPE WARP, the outdoor cell in front of the door last entered from the outdoors into a place that is
//! not outdoors (`Game::update_escape_warp`, lib.rs), not the healing place a whiteout wakes at. It works only on maps whose
//! header has `allowEscaping` (`Map::allow_escaping`).
//!
//! NO ESCAPE WARP RECORDED IS A REFUSAL: the player is never sent somewhere he did not come from. A save from before the escape warp
//! was kept has none (core::State::escape_warp is None); it loads, the rope and DIG are refused ("not the time") with nothing used
//! up, and the first door taken from the outdoors records one, as in any game. A warp that names a map this game does not hold is a
//! refusal as well, checked before anything is used.
use crate::core::{Data, State};
use crate::{Cell, Game, World, SOUTH};

/// A place to warp to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Destination {
    pub map: String,
    pub cell: Cell,
}

/// Why the effect did not happen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal {
    /// The map does not allow it (a house, a gym, the open air), or there is nowhere to go: FireRed's "not the time" line,
    /// nothing used up.
    NotHere,
    /// The bag holds no rope.
    NoRope,
}

/// CanUseEscapeRopeOnCurrMap: the map header's allowEscaping.
pub fn allowed(world: &World, map: &str) -> bool {
    world.maps.iter().any(|m| m.id == map && m.allow_escaping)
}

/// Where the effect takes the player: the escape warp, if there is one and it is a place this game holds.
pub fn destination(world: &World, escape: Option<&(String, Cell)>) -> Option<Destination> {
    let (map, cell) = escape?;
    let m = world.maps.iter().find(|m| &m.id == map)?;
    m.in_bounds(*cell).then(|| Destination { map: map.clone(), cell: *cell })
}

/// ResetInitialPlayerAvatarState (item_use.c 644, called by Overworld_ResetStateAfterDigEscRope): he arrives on foot, facing
/// south. The one place that clears the avatar's state for this effect: today he has only his feet (no bicycle, no surfing yet), so
/// only the facing is set; whoever builds riding adds the mount's reset here.
pub fn reset_avatar(game: &mut Game) {
    game.facing = SOUTH;
}

/// Overworld_ResetStateAfterDigEscRope and ...Teleport (overworld.c): off the Cycling Road (FLAG_SYS_ON_CYCLING_ROAD) and Route 16's scene
/// (VAR_MAP_SCENE_ROUTE16) back to its start.
pub fn leave_the_road(state: &mut State) {
    state.events.flag_clear(crate::riding::FLAG_SYS_ON_CYCLING_ROAD);
    let _ = state.events.var_set(0x405E, 0);
}

/// DIG (the field move, fldeff_dig.c): where it is allowed and there is somewhere to go, the destination; nothing is used up.
/// The field-moves piece calls this from its row for DIG.
pub fn dig(world: &World, game: &Game, _state: &State) -> Result<Destination, Refusal> {
    if !allowed(world, &game.map) {
        return Err(Refusal::NotHere);
    }
    destination(world, game.escape_warp.as_ref()).ok_or(Refusal::NotHere)
}

/// TELEPORT (the field move, fldeff_teleport.c SetUpFieldMove_Teleport 12-21): where the map's type is a route, a town, a city or an
/// ocean route (Overworld_MapTypeAllowsTeleportAndFly: not a house, a cave, a gym), the destination is the heal location last used
/// (`State::respawn`, as saved): Task_DoTeleportFieldEffect calls SetWarpDestinationToLastHealLocation (field_effect.c 2431), which is
/// gSaveBlock1Ptr->lastHealLocation (overworld.c 622-625), set by SetLastHealLocationWarp to the heal location's own map and cell
/// (overworld.c 632-637, heal_locations.json): the cell outside the Center's door or the house's, where FLY lands, not the cell inside
/// where a whiteout wakes. Nothing is used up. Where it is not allowed, FireRed's "Can't use that here." (the card's line); a saved index
/// with no heal location this game holds is the same refusal, never a warp somewhere else.
pub fn teleport(world: &World, game: &Game, state: &State) -> Result<Destination, Refusal> {
    if !crate::town_map::allows_fly(world, &game.map) {
        return Err(Refusal::NotHere);
    }
    let spot = usize::from(state.respawn).checked_sub(1).and_then(|i| world.respawns.get(i)).ok_or(Refusal::NotHere)?;
    let map = spot.fly_map.as_ref().ok_or(Refusal::NotHere)?;
    let cell = Cell(spot.fly_x, spot.fly_y);
    let held = world.maps.iter().find(|m| &m.id == map).is_some_and(|m| m.in_bounds(cell));
    held.then(|| Destination { map: map.clone(), cell }).ok_or(Refusal::NotHere)
}

/// ItemUseOutOfBattle_EscapeRope: allowed here and somewhere to go, the rope used up (RemoveUsedItem), the destination. Refused
/// (nothing used) where the map does not allow it or there is no escape warp to go to.
pub fn use_rope(data: &Data, world: &World, game: &Game, state: &mut State) -> Result<Destination, Refusal> {
    if !allowed(world, &game.map) {
        return Err(Refusal::NotHere);
    }
    let dest = destination(world, game.escape_warp.as_ref()).ok_or(Refusal::NotHere)?;
    let rope = data.ids["ITEM_ESCAPE_ROPE"];
    if !state.bag.remove(data, rope, 1) {
        return Err(Refusal::NoRope);
    }
    Ok(dest)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Input, NORTH};

    fn world() -> World {
        World::load(&crate::game_data("world.json")).expect("world.json")
    }

    fn walk_through(world: &World, from: &str, at: Cell) -> Game {
        let mut game = Game::new(world, from);
        game.position = at;
        game.elevation = world.map(from).elevation(at);
        game.facing = NORTH;
        let up = Input { direction: Some(NORTH), run: false, interact: false };
        for _ in 0..200 {
            game.tick(world, up);
            if game.map != from {
                break;
            }
        }
        game
    }

    /// The same path on made zones (FireRed's events `BY` cells further on grids of their own): the way in saves the cell in front
    /// of the zone's own mouth, and DIG and the ESCAPE ROPE inside both go back to that cell.
    #[test]
    fn dig_and_the_escape_rope_go_back_to_the_made_zone_s_door() {
        const BY: Cell = Cell(1, 1);
        let world = crate::made_grids::laid(&world(), &["route4", "mt_moon_1f"], BY);
        let data = Data::source();
        let front = Cell(19, 6).offset(BY);
        let game = walk_through(&world, "route4", front);
        assert_eq!(game.map, "mt_moon_1f", "through the made mouth");
        assert_eq!(game.escape_warp, Some(("route4".to_string(), front)));
        let mut state = State::new(&data, 7, 3);
        let back = Ok(Destination { map: "route4".into(), cell: front });
        assert_eq!(dig(&world, &game, &state), back);
        assert!(state.bag.add(&data, &mut state.events, data.ids["ITEM_ESCAPE_ROPE"], 1));
        assert_eq!(use_rope(&data, &world, &game, &mut state), back);
        assert!(world.map("route4").terrain_walkable(front), "he lands on a walked cell of the zone");
    }

    /// Overworld_ResetStateAfterTeleport and ...DigEscRope: leaving by either clears the Cycling Road and Route 16's scene.
    #[test]
    fn an_escape_leaves_the_cycling_road() {
        let data = Data::source();
        let mut state = State::new(&data, 7, 3);
        state.events.flag_set(crate::riding::FLAG_SYS_ON_CYCLING_ROAD);
        state.events.var_set(0x405E, 1).unwrap();
        leave_the_road(&mut state);
        assert!(!state.events.flag_get(crate::riding::FLAG_SYS_ON_CYCLING_ROAD));
        assert_eq!(state.events.var_get(0x405E).unwrap(), 0);
    }

    /// TELEPORT takes him to the heal location last used (its own cell outside the door, where FLY lands, not the whiteout's cell inside)
    /// from a route, a town or a city; a house, a cave and a gym refuse it, and so does a saved index with no heal location.
    #[test]
    fn teleport_returns_to_the_last_heal_spot_outdoors_and_refuses_indoors_and_in_caves() {
        let world = world();
        let data = Data::source();
        let mut state = State::new(&data, 7, 3);
        // A new game's heal location is Pallet Town's (outside the player's house); Viridian City's is another.
        let route = Game::new(&world, "route1");
        let home = &world.respawns[usize::from(state.respawn) - 1];
        assert_eq!(home.fly_map.as_deref(), Some("pallet"));
        assert_eq!(teleport(&world, &route, &state), Ok(Destination { map: "pallet".into(), cell: Cell(home.fly_x, home.fly_y) }));
        let wake_map = world.respawn(state.respawn).expect("a loaded respawn map").0;
        assert_ne!(teleport(&world, &route, &state).map(|d| d.map), Ok(wake_map), "not the whiteout's cell indoors");
        let center = world.respawns.iter().position(|r| r.map.as_deref() == Some("viridian_center")).expect("a heal place") as u16 + 1;
        state.respawn = center;
        let spot = &world.respawns[usize::from(center) - 1];
        assert_eq!(spot.fly_map.as_deref(), Some("viridian"));
        assert_eq!(teleport(&world, &route, &state), Ok(Destination { map: "viridian".into(), cell: Cell(spot.fly_x, spot.fly_y) }), "the heal spot used last, outside the Center");
        // The same cell FLY lands on for Viridian City.
        let fly = crate::town_map::fly_destination(&world, "MAPSEC_PALLET_TOWN", crate::town_map::section_of(&world, "viridian").expect("a section"), |_| true);
        assert_eq!(teleport(&world, &route, &state), Ok(fly.ok().expect("FLY to Viridian City")));
        // A saved index with no heal location: refused, never a warp somewhere else.
        let mut lost = state.clone();
        lost.respawn = world.respawns.len() as u16 + 1;
        assert_eq!(teleport(&world, &route, &lost), Err(Refusal::NotHere));
        lost.respawn = 0;
        assert_eq!(teleport(&world, &route, &lost), Err(Refusal::NotHere));
        // A town and a city too.
        assert!(teleport(&world, &Game::new(&world, "pallet"), &state).is_ok());
        assert!(teleport(&world, &Game::new(&world, "viridian"), &state).is_ok());
        // Indoors and in a cave: FireRed's refusal.
        assert_eq!(teleport(&world, &Game::new(&world, "route4_center"), &state), Err(Refusal::NotHere));
        assert_eq!(teleport(&world, &Game::new(&world, "mt_moon_1f"), &state), Err(Refusal::NotHere));
    }

    /// The path a player takes: walk into Mt. Moon from Route 4 (the escape warp is saved where FireRed saves it), use the
    /// ESCAPE ROPE inside (it is used up and the destination is the cell outside the cave's mouth), in a house it is FireRed's
    /// refusal and nothing is used up, a save with no escape warp or one that names a map this game does not hold is a refusal that
    /// keeps the rope (never a warp somewhere he did not come from, never a panic), and a save from before the field loads.
    #[test]
    fn the_escape_rope_from_mt_moon_goes_to_the_cave_s_door_and_refuses_where_it_cannot() {
        let world = world();
        let data = Data::source();
        // Route 4, one step south of the cave's mouth at (19, 5), walking north onto it.
        let mut game = walk_through(&world, "route4", Cell(19, 6));
        assert_eq!(game.map, "mt_moon_1f", "through the cave's mouth");
        assert_eq!(game.escape_warp, Some(("route4".to_string(), Cell(19, 6))), "the cell in front of the mouth (the player faced north)");
        let mut state = State::new(&data, 7, 3);
        let rope = data.ids["ITEM_ESCAPE_ROPE"];
        assert!(state.bag.add(&data, &mut state.events, rope, 1));
        let dest = use_rope(&data, &world, &game, &mut state).expect("Mt. Moon allows it");
        assert_eq!(dest, Destination { map: "route4".into(), cell: Cell(19, 6) }, "outside the cave's door");
        assert!(!state.bag.has(&data, rope, 1), "the rope is gone");
        // The same rope in a house: refused, kept.
        assert!(state.bag.add(&data, &mut state.events, rope, 1));
        let house = Game::new(&world, "route4_center");
        assert_eq!(use_rope(&data, &world, &house, &mut state), Err(Refusal::NotHere));
        assert!(state.bag.has(&data, rope, 1), "a refused rope is not used up");
        // No escape warp recorded (a save from before it was kept): a refusal, the rope kept, DIG refused too.
        let mut old = game.clone();
        old.escape_warp = None;
        assert_eq!(use_rope(&data, &world, &old, &mut state), Err(Refusal::NotHere));
        assert_eq!(dig(&world, &old, &state), Err(Refusal::NotHere));
        assert!(state.bag.has(&data, rope, 1), "no escape warp keeps the rope");
        // A warp that names a map this game does not hold, or a cell off its map: a refusal, never a panic.
        let mut lost = game.clone();
        lost.escape_warp = Some(("a_map_this_game_does_not_hold".to_string(), Cell(3, 3)));
        assert_eq!(use_rope(&data, &world, &lost, &mut state), Err(Refusal::NotHere));
        lost.escape_warp = Some(("route4".to_string(), Cell(-5, 900)));
        assert_eq!(use_rope(&data, &world, &lost, &mut state), Err(Refusal::NotHere));
        assert!(state.bag.has(&data, rope, 1), "the rope is kept");
        // No rope, no effect (DIG needs none).
        state.bag.remove(&data, rope, 1);
        assert_eq!(use_rope(&data, &world, &game, &mut state), Err(Refusal::NoRope));
        assert_eq!(dig(&world, &game, &state).map(|d| d.map), Ok("route4".to_string()));
        assert_eq!(dig(&world, &house, &state), Err(Refusal::NotHere));
        // The door of a house (outdoors to indoors) sets it too.
        let out = walk_through(&world, "route4", Cell(12, 6));
        assert_eq!(out.map, "route4_center");
        assert_eq!(out.escape_warp, Some(("route4".to_string(), Cell(12, 6))));
        // A save from before the field was kept: the field is absent, it loads, and the effect is refused until a door sets it.
        let mut json = serde_json::to_value(&state).unwrap();
        assert!(json.as_object_mut().unwrap().remove("escape_warp").is_some(), "the save writes the field");
        let loaded: State = serde_json::from_value(json).expect("an old save loads");
        assert!(loaded.escape_warp.is_none());
        // He arrives on foot, facing south.
        let mut g = game.clone();
        g.facing = NORTH;
        reset_avatar(&mut g);
        assert_eq!(g.facing, SOUTH);
    }
}

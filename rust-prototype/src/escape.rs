//! The ESCAPE ROPE's effect and DIG's (BL-3258): out of a cave to the place FireRed calls the escape warp. Rules only: the game
//! shows the lines, the spin and the warp (escape_scene.rs). One effect behind both: the field-moves piece calls [`dig`] for the
//! move and [`use_rope`] is the item.
//!
//! Source (pokefirered at the pin): item_use.c ItemUseOutOfBattle_EscapeRope and CanUseEscapeRopeOnCurrMap (615-640),
//! RemoveUsedItem (573; the line is gText_PlayerUsedVar2, strings.c 197); fldeff_dig.c SetUpFieldMove_Dig (12-21);
//! field_effect.c StartEscapeRopeFieldEffect and Task_EscapeRopeWarpOut (2086-2130; 60 frames of spinning, then up and out and
//! the warp, SetWarpDestinationToEscapeWarp); overworld.c UpdateEscapeWarp (639-649), SetEscapeWarp, Overworld_ResetStateAfterDigEscRope;
//! field_control_avatar.c 980 (UpdateEscapeWarp at every map warp); global.fieldmap.h allowEscaping.
//!
//! What FireRed does that is not "the last healing place": the destination is the ESCAPE WARP, the outdoor cell in front of
//! the door last entered from the outdoors into a place that is not outdoors (`Game::update_escape_warp`, lib.rs), not the
//! healing place a whiteout wakes at. It works only on maps whose header has `allowEscaping` (`Map::allow_escaping`).
//!
//! A save from before the escape warp was kept has none (core::State::escape_warp is None): the effect then takes the player to the last
//! healing place (the save's respawn), which is where FireRed's own zeroed warp is never meant to be used from; a real game
//! sets it at the first door taken from the outdoors, so only such an old save can lack it, and the healing place is the
//! nearest thing a player would expect. An old save loads either way.
use crate::core::{Data, State};
use crate::{Cell, Game, World};

/// A place to warp to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Destination {
    pub map: String,
    pub cell: Cell,
}

/// Why the effect did not happen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal {
    /// The map does not allow it (a house, a gym, the open air): FireRed's "not the time" line.
    NotHere,
    /// The bag holds no rope.
    NoRope,
}

/// CanUseEscapeRopeOnCurrMap: the map header's allowEscaping.
pub fn allowed(world: &World, map: &str) -> bool {
    world.map(map).allow_escaping
}

/// Where the effect takes the player: the escape warp, or (a save from before it was kept) the last healing place.
pub fn destination(world: &World, escape: Option<&(String, Cell)>, respawn: u16) -> Option<Destination> {
    if let Some((map, cell)) = escape {
        return Some(Destination { map: map.clone(), cell: *cell });
    }
    let r = world.respawns.get(usize::from(respawn).checked_sub(1)?)?;
    Some(Destination { map: r.map.clone()?, cell: Cell(r.x, r.y) })
}

/// DIG (the field move, fldeff_dig.c): where it is allowed, the destination; nothing is used up. The field-moves piece calls this
/// when the player picks DIG from the party card and shows its own lines.
pub fn dig(world: &World, game: &Game, state: &State) -> Result<Destination, Refusal> {
    if !allowed(world, &game.map) {
        return Err(Refusal::NotHere);
    }
    destination(world, game.escape_warp.as_ref(), state.respawn).ok_or(Refusal::NotHere)
}

/// ItemUseOutOfBattle_EscapeRope: allowed here, the rope used up (RemoveUsedItem), the destination. Refused (nothing used) where
/// the map does not allow it.
pub fn use_rope(data: &Data, world: &World, game: &Game, state: &mut State) -> Result<Destination, Refusal> {
    if !allowed(world, &game.map) {
        return Err(Refusal::NotHere);
    }
    let rope = data.ids["ITEM_ESCAPE_ROPE"];
    let dest = destination(world, game.escape_warp.as_ref(), state.respawn).ok_or(Refusal::NotHere)?;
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
        World::load(std::path::Path::new("data/world.json")).expect("world.json")
    }

    /// The path a player takes: walk into Mt. Moon from Route 4 (the escape warp is saved where FireRed saves it), use the
    /// ESCAPE ROPE inside (it is used up and the destination is the cell outside the cave's mouth), in a house it is FireRed's
    /// refusal and nothing is used up, and a save from before the escape warp was kept still loads.
    #[test]
    fn the_escape_rope_from_mt_moon_goes_to_the_cave_s_door_and_a_house_refuses_it() {
        let world = world();
        let data = Data::source();
        // Route 4, one step south of the cave's mouth at (19, 5), walking north onto it.
        let mut game = Game::new(&world, "route4");
        game.position = Cell(19, 6);
        game.elevation = world.map("route4").elevation(game.position);
        game.facing = NORTH;
        let up = Input { direction: Some(NORTH), run: false, interact: false };
        for _ in 0..200 {
            game.tick(&world, up);
            if game.map != "route4" {
                break;
            }
        }
        assert_eq!(game.map, "mt_moon_1f", "through the cave's mouth");
        assert_eq!(game.escape_warp, Some(("route4".to_string(), Cell(19, 6))), "the cell in front of the mouth (the player faced north)");
        // He walks in a little; nothing changes the escape warp inside.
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
        // No rope, no effect (DIG needs none).
        state.bag.remove(&data, rope, 1);
        assert_eq!(use_rope(&data, &world, &game, &mut state), Err(Refusal::NoRope));
        assert_eq!(dig(&world, &game, &state).map(|d| d.map), Ok("route4".to_string()));
        assert_eq!(dig(&world, &house, &state), Err(Refusal::NotHere));
        // The door of a house (outdoors to indoors) sets it too, and VIRIDIAN FOREST is the exception.
        let mut out = Game::new(&world, "route4");
        out.position = Cell(12, 6);
        out.elevation = world.map("route4").elevation(out.position);
        out.facing = NORTH;
        for _ in 0..200 {
            out.tick(&world, up);
            if out.map != "route4" {
                break;
            }
        }
        assert_eq!(out.map, "route4_center");
        assert_eq!(out.escape_warp, Some(("route4".to_string(), Cell(12, 6))));
        // A save from before the field was kept: the field is absent, it loads, and the effect uses the last healing place.
        let mut json = serde_json::to_value(&state).unwrap();
        assert!(json.as_object_mut().unwrap().remove("escape_warp").is_some(), "the save writes the field");
        let old: State = serde_json::from_value(json).expect("an old save loads");
        assert!(old.escape_warp.is_none());
        let wake = destination(&world, None, old.respawn).expect("the healing place");
        assert_eq!(Some(wake.map), world.respawns[usize::from(old.respawn) - 1].map);
    }
}

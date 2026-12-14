//! The way from one place to another over the whole world, by the game's own movement rules (0.10.0 S-3, Y-10: the
//! story smoke walks the story with it). A breadth-first search over (map, cell, elevation): each step is the one
//! `Game::update` would take for that direction, with the same `collision` (ledges jump two cells, doors are entered
//! from the south, people stand in the way), the same `World::destination` across map edges, and the same arrival
//! on a warp tile (`Game::arrive`: the warp's map and cell, a door's threshold cleared). Nothing here moves the player:
//! the caller presses the first direction and asks again, so people who walk are met as they stand.
use crate::{Cell, Collision, EAST, MB_STOP_SPINNING, NORTH, SOUTH, WEST, World, collision, spin_direction, step_elevation, surfable_behavior};
use std::collections::{HashMap, VecDeque};

/// Where a step can start: the map, the cell and the elevation the player stands at.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct At {
    pub map: String,
    pub cell: Cell,
    pub elevation: u8,
}

/// No search looks at more places than this (the whole of Kanto's walkable cells is far less).
const LIMIT: usize = 400_000;

/// The elevation a step from `at` is checked against: FireRed's currentElevation, from the game's own rule (`step_elevation`, also `Game::collision_elevation`).
fn stepping(world: &World, at: &At) -> u8 {
    step_elevation(world, &at.map, at.cell, at.elevation)
}

/// Where one step in direction `d` from `at` ends, as the game moves the player; None where it cannot go.
pub fn step(world: &World, at: &At, d: Cell) -> Option<At> {
    let c = collision(world, &at.map, at.cell, stepping(world, &at), d);
    let distance = match c {
        Collision::None => 1,
        Collision::Ledge => 2,
        _ => return None,
    };
    let (map, to) = world.destination(&at.map, at.cell.offset(Cell(d.0 * distance, d.1 * distance)))?;
    if distance == 2 && !world.map(&map).walkable(to) {
        return None;
    }
    Some(spin(world, arrive(world, map, to, at.elevation), d))
}

/// `step` for a player who has SURF (0.19.0, the sea routes): the jump from land onto the water the Pokemon carries him on, and from the
/// water onto land (surf.rs `start_surf` and `stop_surfing`), are steps too: each is the elevation collision between a surfable cell and
/// a cell that is not (the land is height 3, the water 1). Anything else is `step`'s.
pub fn step_surfing(world: &World, at: &At, d: Cell) -> Option<At> {
    if let Some(next) = step(world, at, d) {
        return Some(next);
    }
    if collision(world, &at.map, at.cell, stepping(world, &at), d) != Collision::Elevation {
        return None;
    }
    let (map, to) = world.destination(&at.map, at.cell.offset(d))?;
    let (here, there) = (surfable_behavior(world.map(&at.map).behavior(at.cell)), surfable_behavior(world.map(&map).behavior(to)));
    if here == there || world.map(&map).warp_taken_at(to).is_some() {
        return None;
    }
    let e = world.map(&map).elevation(to);
    Some(At { map, cell: to, elevation: if e != 0 && e != 15 { e } else { at.elevation } })
}

/// The spinner floor (the Rocket Hideout's B2F and B3F): a step that ends on a spinner tile carries the player on the way the tile
/// points, a step at a time, over any floor, until a wall or a person ends it or a stopping tile does (Game::entered_cell, spin_step).
fn spin(world: &World, at: At, _came: Cell) -> At {
    let mut at = at;
    let mut d = match spin_direction(world.map(&at.map).behavior(at.cell)) {
        Some(d) => d,
        None => return at,
    };
    for _ in 0..200 {
        if collision(world, &at.map, at.cell, stepping(world, &at), d) != Collision::None {
            break;
        }
        let Some((map, to)) = world.destination(&at.map, at.cell.offset(d)) else { break };
        at = arrive(world, map, to, at.elevation);
        let b = world.map(&at.map).behavior(at.cell);
        if b == MB_STOP_SPINNING {
            break;
        }
        if let Some(next) = spin_direction(b) {
            d = next;
        }
    }
    at
}

/// Game::arrive and update_elevation: a warp tile takes the player to its warp; a door's threshold is cleared. A warp event fires on
/// arrival only on a warp tile or on an exit mat's side cell (BL-3282, D-1106: `Map::warp_taken_at`): where a hole drops him is floor.
fn arrive(world: &World, map: String, cell: Cell, elevation: u8) -> At {
    let (mut map, mut cell) = (map, cell);
    if let Some(w) = world.map(&map).warp_taken_at(cell) {
        map = w.map.clone();
        cell = w.to;
        let m = world.map(&map);
        let d = if m.behavior(cell) == 0x69 {
            Some(SOUTH)
        } else if [0x65, 0x67].contains(&m.behavior(cell)) {
            Some(NORTH)
        } else {
            None
        };
        if let Some(d) = d.filter(|d| m.terrain_walkable(cell.offset(*d))) {
            cell = cell.offset(d);
        }
    }
    let e = world.map(&map).elevation(cell);
    let elevation = if e != 0 && e != 15 { e } else { elevation };
    At { map, cell, elevation }
}

/// Every map the walk from `from` can reach and how many cells of it, in the order they were found (a smoke that is stuck says it).
pub fn reach_report(world: &World, from: &At) -> Vec<(String, usize)> {
    let mut seen: std::collections::HashSet<At> = std::collections::HashSet::from([from.clone()]);
    let mut queue = VecDeque::from([from.clone()]);
    let mut counts: Vec<(String, usize)> = vec![(from.map.clone(), 1)];
    while let Some(at) = queue.pop_front() {
        if seen.len() > LIMIT {
            break;
        }
        for d in [NORTH, SOUTH, WEST, EAST] {
            let Some(next) = step(world, &at, d) else { continue };
            if seen.insert(next.clone()) {
                match counts.iter_mut().find(|(m, _)| *m == next.map) {
                    Some(c) => c.1 += 1,
                    None => counts.push((next.map.clone(), 1)),
                }
                queue.push_back(next);
            }
        }
    }
    counts
}

/// Where the walk from `from` is stopped inside `map` by a person or an elevation (not by a wall): the reached cell, the direction and what
/// stands there, with every person of the map as the walk sees it (a smoke that is stuck says it).
pub fn frontier_report(world: &World, from: &At, map: &str) -> Vec<String> {
    let mut seen: std::collections::HashSet<At> = std::collections::HashSet::from([from.clone()]);
    let mut queue = VecDeque::from([from.clone()]);
    let mut out = Vec::new();
    while let Some(at) = queue.pop_front() {
        if seen.len() > LIMIT {
            break;
        }
        for d in [NORTH, SOUTH, WEST, EAST] {
            if at.map == map {
                let c = collision(world, &at.map, at.cell, stepping(world, &at), d);
                if matches!(c, Collision::Npc | Collision::Elevation) {
                    out.push(format!("{:?} {:?} {:?} el{}", at.cell, d, c, at.elevation));
                }
            }
            let Some(next) = step(world, &at, d) else { continue };
            if seen.insert(next.clone()) {
                queue.push_back(next);
            }
        }
    }
    out.push(format!(
        "people of {map}: {}",
        world.map(map).npcs.iter().map(|n| format!("{} {:?} leaving {:?} el{} invisible {}", n.name, n.at, n.leaving, n.elevation, n.invisible)).collect::<Vec<_>>().join("; ")
    ));
    out
}

/// The item balls that shut the way: the scripts of the balls on `from`'s map that stand beside a cell the walk reaches there and leave
/// something beyond them unreached, nearest first. A ball is taken by talking to it and is gone after, so a player whose way is shut
/// by one takes it and walks on (FireRed's Hideout B2F has balls in its corridors).
pub fn blocking_items(world: &World, from: &At) -> Vec<(String, String)> {
    let mut seen: std::collections::HashSet<At> = std::collections::HashSet::from([from.clone()]);
    let mut queue = VecDeque::from([from.clone()]);
    let mut out: Vec<(String, String)> = Vec::new();
    while let Some(at) = queue.pop_front() {
        if seen.len() > LIMIT {
            break;
        }
        for d in [NORTH, SOUTH, WEST, EAST] {
            if collision(world, &at.map, at.cell, stepping(world, &at), d) == Collision::Npc {
                let q = at.cell.offset(d);
                if let Some(n) = world.map(&at.map).npcs.iter().find(|n| n.claims(q) && n.graphics == "OBJ_EVENT_GFX_ITEM_BALL") {
                    let found = (at.map.clone(), n.script.clone());
                    if !out.contains(&found) {
                        out.push(found);
                    }
                }
            }
            let Some(next) = step(world, &at, d) else { continue };
            if seen.insert(next.clone()) {
                queue.push_back(next);
            }
        }
    }
    out
}

/// The directions from `from` to `map` (to `cell` on it, or anywhere on it when None), shortest in steps; None
/// when there is no way. An empty list: already there.
pub fn route(world: &World, from: &At, map: &str, cell: Option<Cell>) -> Option<Vec<Cell>> {
    route_by(world, from, map, cell, &step)
}

/// `route` for a player who has SURF: the water is a way (`step_surfing`).
pub fn route_surfing(world: &World, from: &At, map: &str, cell: Option<Cell>) -> Option<Vec<Cell>> {
    route_by(world, from, map, cell, &step_surfing)
}

thread_local! {
    /// The cells a walker was turned back at (`shut`): no way found by `route` or `route_surfing` on this thread steps onto one.
    static SHUT: std::cell::RefCell<Vec<(String, Cell)>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// A cell the game turned the walker back at, by a script the world's collision does not know (a gate's guard before the drink, the
/// Cycling Road's gate without the bicycle on): no way is found over it until `open_all`. True when the cell was not shut before.
pub fn shut(map: &str, cell: Cell) -> bool {
    SHUT.with(|s| {
        let mut s = s.borrow_mut();
        let new = !s.iter().any(|(m, c)| m == map && *c == cell);
        if new {
            s.push((map.to_string(), cell));
        }
        new
    })
}

/// Every cell `shut` closed is open again (the story smoke: at each beat, since what a guard wanted may have been given).
pub fn open_all() {
    SHUT.with(|s| s.borrow_mut().clear());
}

fn route_by(world: &World, from: &At, map: &str, cell: Option<Cell>, step: &dyn Fn(&World, &At, Cell) -> Option<At>) -> Option<Vec<Cell>> {
    let there = |a: &At| a.map == map && cell.map_or(true, |c| c == a.cell);
    if there(from) {
        return Some(vec![]);
    }
    let shut: Vec<(String, Cell)> = SHUT.with(|s| s.borrow().clone());
    let step = |world: &World, at: &At, d: Cell| step(world, at, d).filter(|next| !shut.iter().any(|(m, c)| *m == next.map && *c == next.cell));
    let mut came: HashMap<At, (At, Cell)> = HashMap::new();
    let mut queue = VecDeque::from([from.clone()]);
    while let Some(at) = queue.pop_front() {
        if came.len() > LIMIT {
            return None;
        }
        for d in [NORTH, SOUTH, WEST, EAST] {
            let Some(next) = step(world, &at, d) else { continue };
            if next == *from || came.contains_key(&next) {
                continue;
            }
            came.insert(next.clone(), (at.clone(), d));
            if there(&next) {
                let mut path = vec![d];
                let mut back = at.clone();
                while back != *from {
                    let (prev, d) = came[&back].clone();
                    path.push(d);
                    back = prev;
                }
                path.reverse();
                return Some(path);
            }
            queue.push_back(next);
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn world() -> World {
        World::load(&crate::game_data("world.json")).unwrap()
    }

    /// From the bedroom's start (new_game.c: 2F, 6,6) down the stairs, out of the house, through Pallet Town to
    /// Route 1 and on to Viridian City: every step one the game would take, in order.
    #[test]
    fn the_way_from_the_bedroom_to_viridian_city() {
        let w = world();
        let start = At { map: "bedroom".into(), cell: Cell(6, 6), elevation: w.map("bedroom").elevation(Cell(6, 6)) };
        let path = route(&w, &start, "viridian", None).expect("a way to Viridian City");
        let mut at = start.clone();
        let mut maps = vec![at.map.clone()];
        for d in &path {
            at = step(&w, &at, *d).expect("each step can be taken");
            if maps.last() != Some(&at.map) {
                maps.push(at.map.clone());
            }
        }
        assert_eq!(at.map, "viridian");
        assert_eq!(maps, ["bedroom", "home", "pallet", "route1", "viridian"]);
        // Route 1's ledges are jumped one way only: the way back up from Viridian goes round them.
        assert!(route(&w, &at, "pallet", None).is_some());
        assert_eq!(route(&w, &start, "bedroom", Some(Cell(6, 6))), Some(vec![]));
    }
    /// The Rocket Hideout's B4F (0.17.0): the stairs side does not join the barrier side (FireRed's map; the LIFT KEY from the grunt by the
    /// stairs and the lift from B1F lead to the side where the two grunts at the barrier stand), so no way leads from the stairs at 11,15
    /// to a cell beside either of them on this floor; from the lift's side, one does.
    #[test]
    fn the_hideout_s_b4f_stairs_side_is_cut_off_from_the_barrier_side() {
        let w = world();
        let at = |c: Cell| At { map: "rocket_hideout_b4f".into(), cell: c, elevation: w.map("rocket_hideout_b4f").elevation(c) };
        for spot in [Cell(16, 15), Cell(17, 14), Cell(19, 15), Cell(20, 14)] {
            assert!(route(&w, &at(Cell(11, 15)), "rocket_hideout_b4f", Some(spot)).is_none(), "{spot:?} reached from the stairs");
        }
        assert!(route(&w, &at(Cell(17, 16)), "rocket_hideout_b4f", Some(Cell(16, 15))).is_some(), "the lift's side reaches the grunt");
    }
    /// The Rocket Hideout's lift (0.17.0): from B1F's stairs a way leads over B2F and B1F's lower half to the lift, with no person in
    /// the halls; and an item ball that stands in B2F's corridor shuts it until it is taken (the finder names it, the smoke takes it).
    #[test]
    fn the_way_to_the_hideout_s_lift() {
        let mut w = world();
        let from = At { map: "rocket_hideout_b1f".into(), cell: Cell(17, 2), elevation: 3 };
        assert!(route(&w, &from, "rocket_hideout_elevator", None).is_some(), "a way from B1F's stairs to the lift");
        assert!(blocking_items(&w, &from).is_empty());
        let ball = |c: Cell| serde_json::from_value::<crate::Npc>(serde_json::json!({
            "at": [c.0, c.1], "name": "ITEM BALL", "lines": [], "script": "RocketHideout_B2F_EventScript_ItemTest", "elevation": 3,
            "movement": "MOVEMENT_TYPE_FACE_DOWN", "graphics": "OBJ_EVENT_GFX_ITEM_BALL"
        })).unwrap();
        let b2f = w.maps.iter_mut().find(|m| m.id == "rocket_hideout_b2f").unwrap();
        b2f.npcs.push(ball(Cell(15, 3)));
        let on_b2f = At { map: "rocket_hideout_b2f".into(), cell: Cell(14, 3), elevation: 3 };
        let found = blocking_items(&w, &on_b2f);
        assert_eq!(found.first(), Some(&("rocket_hideout_b2f".to_string(), "RocketHideout_B2F_EventScript_ItemTest".to_string())), "the ball in the corridor shuts the way");
    }
    /// The Rocket Hideout's spinner floor (B2F and B3F) is part of the way down to GIOVANNI (0.16.0 R-12): a way from B1F's entrance to
    /// B4F exists, every step of it is one the game takes (`step` slides the player on a spinner tile as `Game::spin_step` does), and
    /// it ends on B4F.
    #[test]
    fn the_way_down_the_hideout_goes_over_its_spinner_floor() {
        let w = world();
        let door = w.map("rocket_hideout_b1f").warps.iter().find(|x| x.map == "celadon_game_corner").expect("the way in from the Game Corner").at;
        let start = At { map: "rocket_hideout_b1f".into(), cell: door, elevation: w.map("rocket_hideout_b1f").elevation(door) };
        let path = route(&w, &start, "rocket_hideout_b4f", None).expect("a way down to B4F");
        let mut at = start.clone();
        let mut slid = false;
        for d in &path {
            let next = step(&w, &at, *d).expect("each step can be taken");
            slid |= next.map == at.map && (next.cell.0 - at.cell.0).abs() + (next.cell.1 - at.cell.1).abs() > 1;
            at = next;
        }
        assert_eq!(at.map, "rocket_hideout_b4f");
        assert!(slid, "the way goes over a spinner tile that carries the player more than one cell");
    }
    /// 0.19.0: with SURF the sea is a way: from Pallet Town's shore a way to Cinnabar Island exists over Route 21, and none without it.
    #[test]
    fn with_surf_the_sea_is_a_way_from_pallet_town_to_cinnabar() {
        let w = world();
        let door = w.map("pallet").warps[0].at;
        let start = At { map: "pallet".into(), cell: door, elevation: w.map("pallet").elevation(door) };
        let by_land = route(&w, &start, "cinnabar_island", None);
        let by_sea = route_surfing(&w, &start, "cinnabar_island", None).expect("Route 21 joins Pallet Town to Cinnabar Island by sea");
        assert!(by_land.is_none() && !by_sea.is_empty(), "the sea is the only way, and it is a way only with SURF");
    }

    /// K15 (story_smoke_marsh.rs): the Power Plant's two doors stand on Route 10's far bank, so a walk from Route 10's Center finds no way to it
    /// (`Act::Go` stood at "no way" for ever), and with SURF a way over the water exists (`Act::Sail`, as the P15 beat of story_smoke_after.rs does).
    #[test]
    fn the_power_plant_is_reached_from_route_10_by_sea_and_not_on_foot() {
        let w = world();
        let door = w.map("route10").warps.iter().find(|x| x.map == "route10_center").expect("Route 10's Center door").at;
        let start = At { map: "route10".into(), cell: door, elevation: w.map("route10").elevation(door) };
        let by_land = route(&w, &start, "power_plant", None);
        let by_sea = route_surfing(&w, &start, "power_plant", None).expect("the plant's door is a way over Route 10's water");
        assert!(by_land.is_none() && !by_sea.is_empty(), "the plant is reached over the water only, so the K15 beat sails");
    }

    /// P03 and P04 (story_smoke_rainbow.rs): FireRed's Icefall Cave (FourIsland map.json: its door at (38, 12); the entrance's way out at
    /// (17, 30), FourIsland_IcefallCave_Entrance map.json) is joined to Four Island's harbor by water. From the back room, where LORELEI's
    /// thanks leave the player (FourIsland_IcefallCave_Back scripts.inc 77-86) and P04 begins, a walk finds no way to the harbor:
    /// P04 stood at (12, 22) on 0.20.2 with its SURF knower in the party (BUG-fabf2efb), its first act a Go.
    /// With SURF a way exists both ways, so the beats sail, as the Cerulean Cave and Power Plant beats do.
    #[test]
    fn the_icefall_cave_and_four_island_s_harbor_are_joined_by_water_and_not_on_foot() {
        let w = world();
        let back = At { map: "icefall_cave_back".into(), cell: Cell(12, 22), elevation: w.map("icefall_cave_back").elevation(Cell(12, 22)) };
        assert!(route(&w, &back, "four_island_harbor", None).is_none(), "no way on foot from the back room to the harbor");
        assert!(route_surfing(&w, &back, "four_island_harbor", None).is_some_and(|p| !p.is_empty()), "a way with SURF from the back room to the harbor");
        let door = w.map("four_island").warps.iter().find(|x| x.map == "four_island_harbor").expect("Four Island's harbor door").at;
        let harbor = At { map: "four_island".into(), cell: door, elevation: w.map("four_island").elevation(door) };
        assert!(route(&w, &harbor, "icefall_cave_back", None).is_none(), "no way on foot from the harbor's door to the back room");
        assert!(route_surfing(&w, &harbor, "icefall_cave_back", None).is_some_and(|p| !p.is_empty()), "a way with SURF from the harbor's door to the back room");
    }

    /// P06 and P07 (story_smoke_rainbow.rs): FireRed's Water Labyrinth is a sea route (FiveIsland_WaterLabyrinth map.json: Five Island to
    /// its south, Resort Gorgeous to its north), the EGG's man stands in it (FiveIsland_WaterLabyrinth scripts.inc). From the Rocket
    /// Warehouse, where P05 ends, a walk finds no way to it: P06 stood at (4, 6) on 0.20.2 (BUG-f0f40519), its first act a Go. With SURF
    /// a way to beside the man exists, and from there one to Five Island's harbor, where P07's ferry sails.
    #[test]
    fn the_water_labyrinth_s_man_is_reached_by_water_and_left_by_water() {
        let w = world();
        let warehouse = At { map: "rocket_warehouse".into(), cell: Cell(4, 6), elevation: w.map("rocket_warehouse").elevation(Cell(4, 6)) };
        assert!(route(&w, &warehouse, "water_labyrinth", None).is_none(), "no way on foot from the warehouse to the labyrinth");
        let man = w.map("water_labyrinth").npcs.iter().find(|n| n.script.ends_with("EggGentleman")).expect("the EGG's man").at;
        let (beside, way) = [Cell(0, 1), Cell(0, -1), Cell(-1, 0), Cell(1, 0)]
            .iter()
            .filter_map(|d| route_surfing(&w, &warehouse, "water_labyrinth", Some(man.offset(*d))).map(|p| (man.offset(*d), p)))
            .min_by_key(|(_, p)| p.len())
            .expect("a way with SURF from the warehouse to beside the EGG's man");
        assert!(!way.is_empty());
        let there = At { map: "water_labyrinth".into(), cell: beside, elevation: w.map("water_labyrinth").elevation(beside) };
        assert!(route_surfing(&w, &there, "five_island_harbor", None).is_some_and(|p| !p.is_empty()), "a way with SURF from beside the man to Five Island's harbor");
    }

    /// The maps a way passes, in order.
    fn maps_of(w: &World, start: &At, path: &[Cell]) -> Vec<String> {
        let mut at = start.clone();
        let mut maps = vec![at.map.clone()];
        for d in path {
            at = step(w, &at, *d).expect("each step can be taken");
            if maps.last() != Some(&at.map) {
                maps.push(at.map.clone());
            }
        }
        maps
    }

    /// K07, K11, K13: Saffron's gate guards turn a player back until they have had a drink, and the world's collision does not know it.
    /// With the cells the guard of Route 8's gate turns him back at shut (`shut`, what the story smoke does when it is turned back), the way
    /// from Lavender Town to Celadon City goes round Saffron City, by the Underground Path; `open_all` opens them again.
    #[test]
    fn a_shut_gate_sends_the_way_round_by_the_underground_path() {
        let w = world();
        let door = w.map("lavender").warps.iter().find(|x| x.map == "lavender_center").expect("Lavender's Center door").at;
        let start = At { map: "lavender".into(), cell: door, elevation: w.map("lavender").elevation(door) };
        let gate = w.map("route8_gate_west");
        for x in 0..gate.width() as i32 {
            for y in 0..gate.height() as i32 {
                shut("route8_gate_west", Cell(x, y));
            }
        }
        let round = route(&w, &start, "celadon", None).expect("a way to Celadon City that does not pass Route 8's gate");
        let maps = maps_of(&w, &start, &round);
        assert!(!maps.iter().any(|m| m == "saffron" || m == "route8_gate_west"), "the way goes round Saffron: {maps:?}");
        assert!(maps.iter().any(|m| m.starts_with("underground_path")), "by the Underground Path: {maps:?}");
        assert!(!shut("route8_gate_west", Cell(0, 0)), "a cell shut before is not new");
        open_all();
        let open = route(&w, &start, "celadon", None).expect("a way to Celadon City");
        assert!(open.len() <= round.len(), "with the gate open the way is no longer");
    }
}

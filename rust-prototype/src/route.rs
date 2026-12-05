//! The way from one place to another over the whole world, by the game's own movement rules (0.10.0 S-3, Y-10: the
//! story smoke walks the story with it). A breadth-first search over (map, cell, elevation): each step is the one
//! `Game::update` would take for that direction, with the same `collision` (ledges jump two cells, doors are entered
//! from the south, people stand in the way), the same `World::destination` across map edges, and the same arrival
//! on a warp tile (`Game::arrive`: the warp's map and cell, a door's threshold cleared). Nothing here moves the player:
//! the caller presses the first direction and asks again, so people who walk are met as they stand.
use crate::{Cell, Collision, EAST, MB_STOP_SPINNING, NORTH, SOUTH, WEST, World, collision, spin_direction, surfable_behavior};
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

/// Where one step in direction `d` from `at` ends, as the game moves the player; None where it cannot go.
pub fn step(world: &World, at: &At, d: Cell) -> Option<At> {
    let c = collision(world, &at.map, at.cell, at.elevation, d);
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
    if collision(world, &at.map, at.cell, at.elevation, d) != Collision::Elevation {
        return None;
    }
    let (map, to) = world.destination(&at.map, at.cell.offset(d))?;
    let (here, there) = (surfable_behavior(world.map(&at.map).behavior(at.cell)), surfable_behavior(world.map(&map).behavior(to)));
    if here == there || world.map(&map).warps.iter().any(|w| w.at == to) {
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
        if collision(world, &at.map, at.cell, at.elevation, d) != Collision::None {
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

/// Game::arrive and update_elevation: a warp tile takes the player to its warp; a door's threshold is cleared.
fn arrive(world: &World, map: String, cell: Cell, elevation: u8) -> At {
    let (mut map, mut cell) = (map, cell);
    if let Some(w) = world.map(&map).warps.iter().find(|w| w.at == cell) {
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

/// The directions from `from` to `map` (to `cell` on it, or anywhere on it when None), shortest in steps; None
/// when there is no way. An empty list: already there.
pub fn route(world: &World, from: &At, map: &str, cell: Option<Cell>) -> Option<Vec<Cell>> {
    route_by(world, from, map, cell, &step)
}

/// `route` for a player who has SURF: the water is a way (`step_surfing`).
pub fn route_surfing(world: &World, from: &At, map: &str, cell: Option<Cell>) -> Option<Vec<Cell>> {
    route_by(world, from, map, cell, &step_surfing)
}

fn route_by(world: &World, from: &At, map: &str, cell: Option<Cell>, step: &dyn Fn(&World, &At, Cell) -> Option<At>) -> Option<Vec<Cell>> {
    let there = |a: &At| a.map == map && cell.map_or(true, |c| c == a.cell);
    if there(from) {
        return Some(vec![]);
    }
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
        World::load(std::path::Path::new("data/world.json")).unwrap()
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
}

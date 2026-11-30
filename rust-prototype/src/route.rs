//! The way from one place to another over the whole world, by the game's own movement rules (0.10.0 S-3, Y-10: the
//! story smoke walks the story with it). A breadth-first search over (map, cell, elevation): each step is the one
//! `Game::update` would take for that direction, with the same `collision` (ledges jump two cells, doors are entered
//! from the south, people stand in the way), the same `World::destination` across map edges, and the same arrival
//! on a warp tile (`Game::arrive`: the warp's map and cell, a door's threshold cleared). Nothing here moves the player:
//! the caller presses the first direction and asks again, so people who walk are met as they stand.
use crate::{Cell, Collision, EAST, NORTH, SOUTH, WEST, World, collision};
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
    Some(arrive(world, map, to, at.elevation))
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
}

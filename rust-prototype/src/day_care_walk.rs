//! D-582 (owner decision 12-06): the scene around the Route 5 Day Care's hand-over. FireRed's script stores and returns the Pokemon and
//! sets what it sets (day_care.rs, untouched); this is only the walking around it.
//!
//! Leaving a Pokemon: after the man's last line he turns, walks to the Day Care's door with the Pokemon one step behind him, the Pokemon
//! goes through it, and the man walks back to where he stood; control returns. Taking it back is the same in reverse: the man walks to
//! the door and through it, comes back in with the Pokemon one step behind him, and walks to where he stood.
//! `plan` is the whole of it as data: who walks which cells and from which step on. The field draws it (the man is his own object, the
//! Pokemon a model of its kind) and gives control back after `steps`.
use crate::{Cell, Map};
use std::collections::{HashMap, VecDeque};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Who {
    Man,
    Pokemon,
}

/// One walk: `who` takes `path` (cell after cell, the first is where he stands) from step `from` on, one cell a step. `gone` is true for the
/// walk that ends through the door: the walker is taken off the map at its last cell.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Walk {
    pub who: Who,
    pub from: u32,
    pub path: Vec<Cell>,
    pub gone: bool,
    /// The walk starts out of the door (a Pokemon coming back in): the walker is put on the map at its first cell.
    pub appears: bool,
}

/// The shortest way over cells one can walk on (four directions), None if there is none.
pub fn route(map: &Map, from: Cell, to: Cell) -> Option<Vec<Cell>> {
    let mut seen: HashMap<Cell, Cell> = HashMap::new();
    let mut queue = VecDeque::from([from]);
    seen.insert(from, from);
    while let Some(c) = queue.pop_front() {
        if c == to {
            let mut path = vec![c];
            let mut at = c;
            while at != from {
                at = seen[&at];
                path.push(at);
            }
            path.reverse();
            return Some(path);
        }
        for d in [Cell(0, 1), Cell(1, 0), Cell(-1, 0), Cell(0, -1)] {
            let n = c.offset(d);
            if map.in_bounds(n) && !seen.contains_key(&n) && (map.terrain_walkable(n) || n == to) && !map.npcs.iter().any(|p| p.at == n && n != from) {
                seen.insert(n, c);
                queue.push_back(n);
            }
        }
    }
    None
}

/// The walks of the scene for the man at `man` and the Day Care's door cell `door`; `leaving`: a Pokemon is left (else one is taken back).
/// The Pokemon starts on the cell beside the man that is nearest to him (`from`: where it stood, the player's cell side) and is one step
/// behind him all the way.
pub fn plan(map: &Map, man: Cell, door: Cell, leaving: bool) -> Option<Vec<Walk>> {
    let there = route(map, man, door)?;
    let back: Vec<Cell> = there.iter().rev().copied().collect();
    if leaving {
        // Man and Pokemon go out together (the Pokemon one cell behind), the Pokemon through the door, the man turns round and comes back.
        let mut behind = vec![man];
        behind.extend(there.iter().copied());
        behind.truncate(there.len());
        Some(vec![
            Walk { who: Who::Man, from: 0, path: there.clone(), gone: false, appears: false },
            Walk { who: Who::Pokemon, from: 1, path: behind.into_iter().chain([door]).collect(), gone: true, appears: false },
            Walk { who: Who::Man, from: there.len() as u32 + 2, path: back, gone: false, appears: false },
        ])
    } else {
        // The man goes through the door; he comes in again with the Pokemon one step behind him and they walk to where he stood.
        let out = there.len() as u32;
        Some(vec![
            Walk { who: Who::Man, from: 0, path: there, gone: true, appears: false },
            Walk { who: Who::Man, from: out + 1, path: back.clone(), gone: false, appears: true },
            Walk { who: Who::Pokemon, from: out + 2, path: back, gone: false, appears: true },
        ])
    }
}

/// How many steps the scene takes: control returns after the last walk's last step.
pub fn steps(walks: &[Walk]) -> u32 {
    walks.iter().map(|w| w.from + w.path.len() as u32).max().unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::World;

    fn room() -> (World, String) {
        let world = World::load(std::path::Path::new("data/world.json")).unwrap();
        let id = world.maps.iter().find(|m| m.source == "Route5_PokemonDayCare").unwrap().id.clone();
        (world, id)
    }

    /// The Route 5 Day Care: the man stands at (4, 4); the door is the middle of the room's three doorway cells (4, 7).
    /// Leaving: the man and the Pokemon walk to the door with the Pokemon one step behind, it goes through, the man walks back, and the scene
    /// is over after the last step. Taking back: the same the other way round. Every cell walked is one a person can stand on, and no two
    /// walkers are ever on one cell at one step, but at the door they go through.
    #[test]
    fn the_man_and_the_pokemon_walk_to_the_door_and_back_over_walkable_cells() {
        let (world, id) = room();
        let map = world.map(&id);
        let (man, door) = (Cell(4, 4), Cell(4, 7));
        for leaving in [true, false] {
            let walks = plan(map, man, door, leaving).expect("a way to the door");
            let mut at: HashMap<(Who, u32), Cell> = HashMap::new();
            for w in &walks {
                assert!(w.path.windows(2).all(|p| (p[0].0 - p[1].0).abs() + (p[0].1 - p[1].1).abs() == 1), "one cell a step: {w:?}");
                for (k, c) in w.path.iter().enumerate() {
                    assert!(map.terrain_walkable(*c) || *c == door, "{c:?} is a cell one can stand on");
                    at.insert((w.who, w.from + k as u32), *c);
                }
            }
            // Never on one cell at one step.
            for t in 0..steps(&walks) {
                if let (Some(a), Some(b)) = (at.get(&(Who::Man, t)), at.get(&(Who::Pokemon, t))) {
                    assert!(a != b || *a == door, "both on {a:?} at step {t} (leaving {leaving})");  // (the door is where one goes through)
                }
            }
            if leaving {
                // The Pokemon is one step behind the man all the way to the door and goes through it.
                let (m, p) = (&walks[0], &walks[1]);
                assert_eq!((m.path[0], *m.path.last().unwrap()), (man, door));
                assert!(p.gone && *p.path.last().unwrap() == door);
                for k in 1..m.path.len() {
                    assert_eq!(at[&(Who::Pokemon, k as u32 + 1)], m.path[k - 1], "one step behind at step {}", k + 1);
                }
                let last = walks.last().unwrap();
                assert_eq!((last.who, *last.path.last().unwrap()), (Who::Man, man), "the man ends where he stood");
            } else {
                assert!(walks[0].gone && walks[0].who == Who::Man, "the man goes through the door first");
                let (m, p) = (&walks[1], &walks[2]);
                assert!(m.appears && p.appears && p.from == m.from + 1, "he comes in, the Pokemon one step behind");
                assert_eq!(*p.path.last().unwrap(), man);
            }
            let n = steps(&walks);
            assert!(n >= 6 && n < 40, "{n} steps");
        }
    }
}

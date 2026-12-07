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

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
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
pub fn route(map: &Map, from: Cell, to: Cell, avoid: Option<Cell>) -> Option<Vec<Cell>> {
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
            if map.in_bounds(n) && !seen.contains_key(&n) && Some(n) != avoid && (map.terrain_walkable(n) || n == to) && !map.npcs.iter().any(|p| p.at == n && n != from) {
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
pub fn plan(map: &Map, man: Cell, door: Cell, leaving: bool, player: Cell) -> Option<Vec<Walk>> {
    let there = route(map, man, door, Some(player))?;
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
        // The man walks to the door and waits there four steps (the Pokemon is fetched); he comes back with the Pokemon, which stands at the
        // door as he steps off it, one step behind him all the way.
        let n = there.len() as u32;
        Some(vec![
            Walk { who: Who::Man, from: 0, path: there, gone: false, appears: false },
            Walk { who: Who::Man, from: n + 3, path: back.clone(), gone: false, appears: false },
            Walk { who: Who::Pokemon, from: n + 4, path: back, gone: false, appears: true },
        ])
    }
}

/// The door the man takes, by where the player stands to talk to him (he faces south, so the player stands below him or beside him): with the
/// player straight below him he goes round the player to the door cell beside the middle one; otherwise straight down to the middle one.
pub fn door_for(man: Cell, player: Cell) -> Cell {
    if player == man.offset(Cell(0, 1)) {
        Cell(man.0 + 1, 7)
    } else {
        Cell(man.0, 7)
    }
}

/// The own script that makes the man's side of `plan` (FireRed's own movement labels, one step each; own-scenes.json): the four variants are
/// the two ways to the door and the two scenes. A test holds each script's steps equal to the plan's path.
pub fn script_for(door: Cell, man: Cell, leaving: bool) -> String {
    format!("OwnScene_DayCare_{}_{}", if leaving { "Leave" } else { "Take" }, if door.0 == man.0 { "Down" } else { "Right" })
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

    /// The man's side as the own script makes it: FireRed's movement labels in order, one step each, as cell steps.
    fn script_moves(label: &str) -> Vec<Cell> {
        let script = crate::own_scenes::file().scripts.iter().find(|s| s.label == label).unwrap_or_else(|| panic!("{label} is in own-scenes.json"));
        script
            .commands
            .iter()
            .filter_map(|c| c.strip_prefix("applymovement 1, "))
            .map(|m| match m {
                "Route23_Movement_WalkDown" => Cell(0, 1),
                "Common_Movement_WalkUp" => Cell(0, -1),
                "Route16_NorthEntrance_1F_Movement_WalkRight" => Cell(1, 0),
                "FourIsland_IcefallCave_Back_Movement_UnusedWalkLeft" => Cell(-1, 0),
                "Common_Movement_FaceDown" => Cell(0, 0),
                other => panic!("{label}: a movement the test does not know: {other}"),
            })
            .filter(|d| *d != Cell(0, 0))
            .collect()
    }

    /// The Route 5 Day Care: the man stands at (4, 4) and the player talks to him from below or from either side. Leaving: the man and the
    /// Pokemon walk to the door with the Pokemon one step behind, it goes through, the man walks back; taking back: the man walks to the door,
    /// waits, and comes back with the Pokemon one step behind him. Every cell walked is one a person can stand on, the player's cell is never
    /// walked, no two walkers are on one cell at one step but at the door, the man's steps are exactly the own script's, and the scene is over
    /// after the last step.
    #[test]
    fn the_man_and_the_pokemon_walk_to_the_door_and_back_over_walkable_cells() {
        let (world, id) = room();
        let map = world.map(&id);
        let man = Cell(4, 4);
        for player in [Cell(4, 5), Cell(3, 4), Cell(5, 4)] {
            let door = door_for(man, player);
            assert!(map.warps.iter().any(|w| w.at == door), "{door:?} is one of the room's doorway cells");
            for leaving in [true, false] {
                let walks = plan(map, man, door, leaving, player).expect("a way to the door");
                let mut at: HashMap<(Who, u32), Cell> = HashMap::new();
                for w in &walks {
                    assert!(w.path.windows(2).all(|p| (p[0].0 - p[1].0).abs() + (p[0].1 - p[1].1).abs() == 1), "one cell a step: {w:?}");
                    for (k, c) in w.path.iter().enumerate() {
                        assert!(map.terrain_walkable(*c) || *c == door, "{c:?} is a cell one can stand on");
                        assert_ne!(*c, player, "the player's cell is never walked");
                        at.insert((w.who, w.from + k as u32), *c);
                    }
                }
                for t in 0..steps(&walks) {
                    if let (Some(a), Some(b)) = (at.get(&(Who::Man, t)), at.get(&(Who::Pokemon, t))) {
                        assert!(a != b || *a == door, "both on {a:?} at step {t} (leaving {leaving})");
                    }
                }
                let men: Vec<&Walk> = walks.iter().filter(|w| w.who == Who::Man).collect();
                let moves: Vec<Cell> = men.iter().flat_map(|w| w.path.windows(2).map(|p| Cell(p[1].0 - p[0].0, p[1].1 - p[0].1))).collect();
                assert_eq!(moves, script_moves(&script_for(door, man, leaving)), "the own script walks what the plan says (player {player:?}, leaving {leaving})");
                let last = men.last().unwrap();
                assert_eq!(*last.path.last().unwrap(), man, "the man ends where he stood");
                let pokemon = walks.iter().find(|w| w.who == Who::Pokemon).unwrap();
                if leaving {
                    // One step behind the man all the way to the door, and through it.
                    assert!(pokemon.gone && *pokemon.path.last().unwrap() == door);
                    for k in 1..men[0].path.len() {
                        assert_eq!(at[&(Who::Pokemon, k as u32 + 1)], men[0].path[k - 1], "one step behind at step {}", k + 1);
                    }
                } else {
                    // Out of the door as the man steps off it, one step behind him, to where he stood.
                    assert!(pokemon.appears && !pokemon.gone && pokemon.path[0] == door && *pokemon.path.last().unwrap() == man);
                    for t in pokemon.from..pokemon.from + pokemon.path.len() as u32 {
                        assert_eq!(at[&(Who::Pokemon, t)], at[&(Who::Man, t - 1)], "one step behind at step {t}");
                    }
                }
                let n = steps(&walks);
                assert!(n >= 6 && n < 40, "{n} steps");
            }
        }
    }
}

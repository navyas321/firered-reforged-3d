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
        // The way starts on the man's own cell, so the Pokemon, a step late, walks that same way: his cell first, the door last.
        let behind = there.clone();
        Some(vec![
            Walk { who: Who::Man, from: 0, path: there.clone(), gone: false, appears: false },
            Walk { who: Who::Pokemon, from: 1, path: behind, gone: true, appears: false },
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

/// How fast a Pokemon walks the last cells to the door (tiles a second): FireRed's walk, 16 ticks a tile.
pub const PACE: f32 = 60. / 16.;

/// Where the drawn Pokemon is this frame and how it is turned.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shown {
    pub at: [f32; 2],
    pub face: [f32; 2],
    pub moving: bool,
}

/// The Pokemon of the scene as the field draws it (the follower's own drawn model, no new kind of object): it follows the man's drawn place
/// along his way one tile behind (`follower::Trail`); leaving, it walks the last tile to the door when he stands in it and is gone there;
/// taking back, it is not there until it comes out of the door as he steps off it. `look` is one frame's look at the man.
#[derive(Clone, Debug)]
pub struct Escort {
    trail: crate::follower::Trail,
    map: String,
    door: [f32; 2],
    leaving: bool,
    /// Taking back: the man has stood in the door and the Pokemon has come out.
    out: bool,
    /// The man has stood in the door.
    at_door: bool,
    gone: bool,
    /// Leaving: where the Pokemon is on its last tiles to the door.
    last: Option<[f32; 2]>,
}

fn dist(a: [f32; 2], b: [f32; 2]) -> f32 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}

impl Escort {
    /// `seed`: where the Pokemon stands before the man sets off (leaving) and `man`: where he stands.
    pub fn new(map: &str, man: [f32; 2], seed: [f32; 2], door: Cell, leaving: bool) -> Self {
        let mut trail = crate::follower::Trail::default();
        trail.reset(map, seed);
        trail.observe(map, man, false, None);
        Escort { trail, map: map.into(), door: [door.0 as f32, door.1 as f32], leaving, out: false, at_door: false, gone: false, last: None }
    }

    /// One look at the man (drawn at `man`, `dt` seconds after the last): the Pokemon's place, None when it is not on the map (not out yet,
    /// or gone through the door).
    pub fn look(&mut self, man: [f32; 2], dt: f32) -> Option<Shown> {
        let at_door = dist(man, self.door) < 0.02;
        if at_door {
            self.at_door = true;
        }
        if self.leaving {
            if self.gone {
                return None;
            }
            if self.at_door && at_door {
                // He stands in the door: it walks the last tile on its own and is gone through it.
                let from = self.last.unwrap_or(self.trail.at());
                let d = dist(from, self.door);
                if d <= PACE * dt.max(1e-3) {
                    self.gone = true;
                    return None;
                }
                let step = PACE * dt.max(1e-3) / d;
                let to = [from[0] + (self.door[0] - from[0]) * step, from[1] + (self.door[1] - from[1]) * step];
                self.last = Some(to);
                return Some(Shown { at: to, face: [(self.door[0] - from[0]) / d, (self.door[1] - from[1]) / d], moving: true });
            }
            self.trail.observe(&self.map, man, false, None);
            return Some(Shown { at: self.trail.at(), face: self.trail.facing(), moving: self.trail.moving() });
        }
        // Taking back: it comes out of the door as he steps off it.
        if !self.out {
            if self.at_door && dist(man, self.door) > 0.3 {
                self.out = true;
                self.trail.reset(&self.map, self.door);
            } else {
                return None;
            }
        }
        self.trail.observe(&self.map, man, false, None);
        Some(Shown { at: self.trail.at(), face: self.trail.facing(), moving: self.trail.moving() })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::World;

    fn room() -> (World, String) {
        let world = World::load(&crate::game_data("world.json")).unwrap();
        let id = world.maps.iter().find(|m| m.source == "Route5_PokemonDayCare").unwrap().id.clone();
        (world, id)
    }

    /// The man's side as the own script makes it, as cell steps: the walking actions of each movement list it applies, read from the
    /// list's own bytes (a list's name does not say how far it walks: FireRed's "UnusedWalkLeft" takes two steps).
    fn script_moves(label: &str) -> Vec<Cell> {
        let script = crate::own_scenes::file().scripts.iter().find(|s| s.label == label).unwrap_or_else(|| panic!("{label} is in own-scenes.json"));
        let data = crate::field::Data::source();
        let ways = [Cell(0, 1), Cell(0, -1), Cell(-1, 0), Cell(1, 0)]; // down, up, left, right
        script
            .commands
            .iter()
            .filter_map(|c| c.strip_prefix("applymovement 1, "))
            .flat_map(|list| {
                let at = data.label(list).unwrap() as usize;
                data.bytes[at..].iter().take_while(|&&a| a != 0xfe).filter_map(|&a| match a {
                    0x08..=0x13 => Some(ways[usize::from((a - 0x08) % 4)]),
                    0x1d..=0x20 => Some(ways[usize::from(a - 0x1d)]),
                    _ => None,
                }).collect::<Vec<_>>()
            })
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
                    // The man is on cell k at step k, the Pokemon starts a step late: on cell k at step k + 1.
                    for k in 0..men[0].path.len() {
                        assert_eq!(at[&(Who::Pokemon, k as u32 + 1)], men[0].path[k], "one step behind at step {}", k + 1);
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

    /// The drawn Pokemon of the scene: the man's drawn place goes along the plan's cells (a tile in 16 frames, the script's pause at the door,
    /// the way back). Leaving, it follows him one tile behind to the door and is gone after, for every later frame; taking back, it is not
    /// there while he fetches it, comes out of the door as he steps off it and follows one tile behind to where he stood.
    #[test]
    fn the_drawn_pokemon_follows_the_man_to_the_door_and_is_gone_after() {
        let (world, id) = room();
        let map = world.map(&id);
        let man = Cell(4, 4);
        let player = Cell(4, 5);
        let door = door_for(man, player);
        for leaving in [true, false] {
            let walks = plan(map, man, door, leaving, player).unwrap();
            let there = &walks[0].path;
            let back = &walks.iter().rev().find(|w| w.who == Who::Man).unwrap().path;
            let pause = if leaving { 48 } else { 64 };
            // The man's drawn place frame by frame.
            let mut frames: Vec<[f32; 2]> = vec![];
            let along = |path: &Vec<Cell>, frames: &mut Vec<[f32; 2]>| {
                for p in path.windows(2) {
                    for f in 1..=16 {
                        let k = f as f32 / 16.;
                        frames.push([p[0].0 as f32 + (p[1].0 - p[0].0) as f32 * k, p[0].1 as f32 + (p[1].1 - p[0].1) as f32 * k]);
                    }
                }
            };
            along(there, &mut frames);
            let door_frame = frames.len();
            let stay = *frames.last().unwrap();
            frames.extend(std::iter::repeat(stay).take(pause));
            let back_from = frames.len();
            along(back, &mut frames);
            let seed = [man.0 as f32, man.1 as f32 - 1.];
            let mut escort = Escort::new(&id, [man.0 as f32, man.1 as f32], seed, door, leaving);
            let mut seen = vec![];
            for (i, f) in frames.iter().enumerate() {
                seen.push((i, escort.look(*f, 1. / 60.)));
            }
            if leaving {
                // One tile behind him on the way (never ahead of him, never more than a tile and a bit off him), through the door at the pause.
                for (i, s) in seen.iter().take(door_frame) {
                    let s = s.expect("it is drawn on the way to the door");
                    assert!(dist(s.at, frames[*i]) <= crate::follower::GAP + 0.05, "frame {i}: {:?} is off the man {:?}", s.at, frames[*i]);
                }
                let gone_at = seen.iter().position(|(_, s)| s.is_none()).expect("it goes through the door");
                assert!(gone_at >= door_frame && gone_at < back_from, "it is gone at the door, frame {gone_at}");
                assert!(seen[gone_at..].iter().all(|(_, s)| s.is_none()), "and stays gone");
            } else {
                // Not there while he goes to the door and waits; out at the door as he steps off it; one tile behind him after.
                assert!(seen.iter().take(back_from).all(|(_, s)| s.is_none()), "not there while he fetches it");
                let first = seen.iter().position(|(_, s)| s.is_some()).expect("it comes out");
                assert!(first >= back_from && first < back_from + 8, "out as he steps off the door: frame {first}");
                assert!(dist(seen[first].1.unwrap().at, [door.0 as f32, door.1 as f32]) < 0.01, "it comes out of the door");
                for (i, s) in seen.iter().skip(first) {
                    assert!(dist(s.unwrap().at, frames[*i]) <= crate::follower::GAP + 0.05, "frame {i}: off the man");
                }
            }
        }
    }
}

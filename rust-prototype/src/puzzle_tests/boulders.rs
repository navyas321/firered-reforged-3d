//! A solver for the boulder floors: the player (STRENGTH on) walks and pushes, as FireRed's rules let him (TryPushBoulder, strength.rs: the
//! boulder moves one cell the way he walks when its cell beyond has no collision and no object and is not a cave door; HandleBoulderFallThroughHole,
//! field_control_avatar.c 1066: a boulder that rests on MB_FALL_WARP is gone; HandleBoulderActivateVictoryRoadSwitch, 1076: one that rests on
//! MB_STRENGTH_BUTTON presses it). The search is over the boulders' cells and the region the player can reach (a push search, as Sokoban's).
use super::*;
use std::collections::{HashSet, VecDeque};

const DIRS: [Cell; 4] = [NORTH, SOUTH, EAST, WEST];

pub struct Floor {
    id: String,
    /// The world with the boulders taken out of the map's people (they move in the search); every other person stays and blocks.
    world: World,
    boulders: Vec<(Cell, u8)>,
    /// Cells no boulder may be pushed onto (to ask for one particular hole).
    forbid: Vec<Cell>,
}

/// Where the search stands: the boulders still on the floor (sorted) and the lowest cell of the region the player can reach.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub struct Stand {
    pub boulders: Vec<Cell>,
    region: (Cell, u8),
}

impl Floor {
    pub fn new(world: &World, id: &str) -> Self {
        let mut w = world.clone();
        let m = w.maps.iter_mut().find(|m| m.id == id).unwrap();
        // Every boulder the map's object table holds (the world keeps only the people always there): one the floor above reveals (what a boulder
        // falling through a hole clears: the flag the object's trainer-type field names) is there when the floor above has been solved first.
        let raw: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(game_data("world.json")).unwrap()).unwrap();
        let maps = raw["maps"].as_array().unwrap();
        let is_boulder = |o: &serde_json::Value| o["script"] == "EventScript_StrengthBoulder";
        let mut boulders = Vec::new();
        let mine = maps.iter().find(|m| m["id"] == id).unwrap();
        for o in mine["npcs"].as_array().unwrap().iter().filter(|o| is_boulder(o)) {
            let at = &o["at"];
            boulders.push((Cell(at[0].as_i64().unwrap() as i32, at[1].as_i64().unwrap() as i32), o["elevation"].as_u64().unwrap() as u8));
        }
        m.npcs.retain(|n| n.script != "EventScript_StrengthBoulder");
        Floor { id: id.into(), world: w, boulders, forbid: Vec::new() }
    }
    pub fn forbidding(mut self, cells: Vec<Cell>) -> Self {
        self.forbid = cells;
        self
    }
    pub fn map(&self) -> &Map {
        self.world.map(&self.id)
    }
    pub fn boulder_count(&self) -> usize {
        self.boulders.len()
    }
    pub fn start(&self, from: Cell) -> (Vec<Cell>, Cell, u8) {
        let e = self.map().elevation(from);
        (self.boulders.iter().map(|b| b.0).collect(), from, if e == 15 { 0 } else { e })
    }
    /// Every cell the player can walk to (with the elevation he has there) from `from`, the boulders where `boulders` says; the warps are reached and not left.
    pub fn reach(&self, boulders: &[Cell], from: Cell, elevation: u8) -> HashSet<(Cell, u8)> {
        let m = self.map();
        let mut seen: HashSet<(Cell, u8)> = HashSet::new();
        let mut queue = VecDeque::new();
        seen.insert((from, elevation));
        queue.push_back((from, elevation));
        while let Some((p, e)) = queue.pop_front() {
            if p != from && (m.behavior(p) == MB_FALL_WARP || m.warps.iter().any(|w| w.at == p)) {
                continue;
            }
            for d in DIRS {
                let q = p.offset(d);
                if boulders.contains(&q) || collision(&self.world, &self.id, p, e, d) != Collision::None {
                    continue;
                }
                let qe = m.elevation(q);
                let ne = if qe == 0 || qe == 15 { e } else { qe };
                if seen.insert((q, ne)) {
                    queue.push_back((q, ne));
                }
            }
        }
        seen
    }
    /// The boulders `d`-pushable from a cell of `reach`: (boulder index, way, the player's cell and elevation as he stands to push).
    fn pushes(&self, boulders: &[Cell], reach: &HashSet<(Cell, u8)>) -> Vec<(usize, Cell, (Cell, u8))> {
        let m = self.map();
        let mut out = Vec::new();
        for (i, &b) in boulders.iter().enumerate() {
            for d in DIRS {
                let from = b.offset(Cell(-d.0, -d.1));
                let to = b.offset(d);
                // A boulder is on the player's own level (the objects of one floor share their elevation).
                let Some(&(_, e)) = reach.iter().find(|(c, _)| *c == from) else { continue };
                if boulders.contains(&to) || self.forbid.contains(&to) || m.behavior(to) == 0x60 || !m.in_bounds(to) {
                    continue;
                }
                if collision(&self.world, &self.id, b, e, d) != Collision::None {
                    continue;
                }
                out.push((i, d, (from, e)));
            }
        }
        out
    }
    /// Breadth-first search over the pushes from the player's start; `goal` is asked of every position reached (the boulders left and the cells the
    /// player can walk to). Returns the number of pushes of the first position that satisfies it.
    pub fn solve_from_any_way_in(&self, world: &World, goal: &dyn Fn(&Floor, &[Cell], &HashSet<(Cell, u8)>) -> bool) -> Option<usize> {
        // Every warp of the floor is a way in (the floors above and below, and the outdoors, each lead to it).
        let mut seen = HashSet::new();
        for w in &self.map().warps {
            let from = entrance(world, &self.id, w.at);
            if seen.insert(from) {
                if let Some(n) = self.solve(from, goal) {
                    return Some(n);
                }
            }
        }
        None
    }
    pub fn solve(&self, from: Cell, goal: &dyn Fn(&Floor, &[Cell], &HashSet<(Cell, u8)>) -> bool) -> Option<usize> {
        let (boulders, p, e) = self.start(from);
        let mut seen: HashSet<Stand> = HashSet::new();
        let mut queue: VecDeque<(Vec<Cell>, Cell, u8, usize)> = VecDeque::new();
        queue.push_back((boulders, p, e, 0));
        let mut expanded = 0usize;
        while let Some((boulders, p, e, n)) = queue.pop_front() {
            let reach = self.reach(&boulders, p, e);
            let mut sorted = boulders.clone();
            sorted.sort_by_key(|c| (c.0, c.1));
            let region = *reach.iter().min_by_key(|(c, e)| (c.0, c.1, *e)).unwrap();
            if !seen.insert(Stand { boulders: sorted, region }) {
                continue;
            }
            if goal(self, &boulders, &reach) {
                return Some(n);
            }
            expanded += 1;
            assert!(expanded < 400_000, "the search is too large for {}", self.id);
            for (i, d, (stand, se)) in self.pushes(&boulders, &reach) {
                let to = boulders[i].offset(d);
                let mut next = boulders.clone();
                if self.map().behavior(to) == MB_FALL_WARP {
                    next.remove(i);
                } else {
                    next[i] = to;
                }
                // He stands where the boulder was.
                let _ = stand;
                queue.push_back((next, boulders[i], e_or(se, self.map().elevation(boulders[i])), n + 1));
            }
        }
        None
    }
}

fn e_or(current: u8, cell: u8) -> u8 {
    if cell == 0 || cell == 15 { current } else { cell }
}

/// Every boulder's cell that is a floor switch (MB_STRENGTH_BUTTON): the cells a boulder rests on to press them.
pub fn buttons(map: &Map) -> Vec<Cell> {
    (0..map.height() as i32).flat_map(|y| (0..map.width() as i32).map(move |x| Cell(x, y))).filter(|c| map.behavior(*c) == MB_STRENGTH_BUTTON).collect()
}

pub fn holes(map: &Map) -> Vec<Cell> {
    (0..map.height() as i32).flat_map(|y| (0..map.width() as i32).map(move |x| Cell(x, y))).filter(|c| map.behavior(*c) == MB_FALL_WARP).collect()
}

/// Where the player stands on arriving through the map's warp `index` of the decomp (arrival_cell).
pub fn entrance(world: &World, id: &str, warp_at: Cell) -> Cell {
    arrival_cell(world, id, warp_at).0
}

//! A solver for the boulder floors: the player (STRENGTH on) walks and pushes, as FireRed's rules let him (TryPushBoulder, strength.rs: the
//! boulder moves one cell the way he walks when its cell beyond has no collision and no object and is not a cave door; HandleBoulderFallThroughHole,
//! field_control_avatar.c 1066: a boulder that rests on MB_FALL_WARP is gone; HandleBoulderActivateVictoryRoadSwitch, 1076: one that rests on
//! MB_STRENGTH_BUTTON presses it). The search is over the boulders' cells and the region the player can reach (a push search, as Sokoban's).
//! What else stands in the way is the player's to clear when he walks up to it: a rock (ROCK SMASH, EventScript_RockSmash), a tree (CUT,
//! EventScript_CutTree) and an item ball (picked up, so gone), each from a cell next to it on its own level; the search takes them out of the way as
//! soon as he can reach one, the move being his as FireRed's scripts let him use it (the badge and a Pokemon that knows it are the story's).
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
    /// The rocks, trees and item balls the player clears by walking up to them (taken out of the world's people like the boulders), with their level.
    breakable: Vec<(Cell, u8)>,
}

/// Where the search stands: the boulders still on the floor (sorted), the rocks, trees and items cleared so far (sorted) and the lowest cell of the
/// region the player can reach.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub struct Stand {
    pub boulders: Vec<Cell>,
    cleared: Vec<Cell>,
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
        // Every rock, tree and item ball of the table, too (the rocks carry a temporary flag and the items a hiding flag, so the world leaves them out like the
        // objects a story event brings: at the player's arrival they are there).
        let clearable = |o: &serde_json::Value| matches!(o["script"].as_str(), Some("EventScript_RockSmash" | "EventScript_CutTree")) || o["graphics"] == "OBJ_EVENT_GFX_ITEM_BALL";
        let mut breakable = Vec::new();
        for o in mine["npcs"].as_array().unwrap().iter().filter(|o| clearable(o)) {
            let at = &o["at"];
            breakable.push((Cell(at[0].as_i64().unwrap() as i32, at[1].as_i64().unwrap() as i32), o["elevation"].as_u64().unwrap() as u8));
        }
        m.npcs.retain(|n| !(n.script == "EventScript_RockSmash" || n.script == "EventScript_CutTree" || n.graphics == "OBJ_EVENT_GFX_ITEM_BALL"));
        Floor { id: id.into(), world: w, boulders, forbid: Vec::new(), breakable }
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
    /// How many rocks, trees and item balls the player clears on this floor.
    pub fn breakable_count(&self) -> usize {
        self.breakable.len()
    }
    pub fn start(&self, from: Cell) -> (Vec<Cell>, Cell, u8) {
        let e = self.map().elevation(from);
        (self.boulders.iter().map(|b| b.0).collect(), from, if e == 15 { 0 } else { e })
    }
    /// Every cell the player can walk to (with the elevation he has there) from `from`, the boulders where `boulders` says; the warps are reached and not left
    /// (a warp event that does not fire, where a hole drops him, is floor: D-1106, `Map::warp_taken_at`).
    pub fn reach(&self, boulders: &[Cell], from: Cell, elevation: u8) -> HashSet<(Cell, u8)> {
        let m = self.map();
        let mut seen: HashSet<(Cell, u8)> = HashSet::new();
        let mut queue = VecDeque::new();
        seen.insert((from, elevation));
        queue.push_back((from, elevation));
        while let Some((p, e)) = queue.pop_front() {
            if p != from && (m.behavior(p) == MB_FALL_WARP || m.warp_taken_at(p).is_some()) {
                continue;
            }
            for d in DIRS {
                let q = p.offset(d);
                if boulders.contains(&q) || collision(&self.world, &self.id, p, crate::step_elevation(&self.world, &self.id, p, e), d) != Collision::None {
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
    /// Every cell something stands on that the player cannot walk through: the boulders and the rocks, trees and items not cleared yet.
    fn walls(&self, boulders: &[Cell], cleared: &[Cell]) -> Vec<Cell> {
        let mut walls = boulders.to_vec();
        walls.extend(self.breakable.iter().map(|b| b.0).filter(|c| !cleared.contains(c)));
        walls
    }
    /// The cells the player can walk to from `from`, with every rock, tree and item he can reach cleared first (added to `cleared`, kept sorted): one
    /// he stands next to, on its level (an object and the player's cell on levels 0 or equal are on one level, as the game's collision reads them),
    /// is gone for good, and a cleared cell may let him reach another, so this goes on until no more can be cleared.
    fn reach_clearing(&self, boulders: &[Cell], cleared: &mut Vec<Cell>, from: Cell, elevation: u8) -> HashSet<(Cell, u8)> {
        loop {
            let reach = self.reach(&self.walls(boulders, cleared), from, elevation);
            let m = self.map();
            // He does not stand on a warp he has reached (it takes him away: `reach` does not go on from one), so he clears nothing from it.
            let stands = |c: &Cell| *c == from || !(m.behavior(*c) == MB_FALL_WARP || m.warp_taken_at(*c).is_some());
            let more: Vec<Cell> = self
                .breakable
                .iter()
                .filter(|(b, be)| !cleared.contains(b) && reach.iter().any(|(c, ce)| stands(c) && DIRS.iter().any(|d| c.offset(*d) == *b) && (*ce == 0 || *be == 0 || ce == be)))
                .map(|b| b.0)
                .collect();
            if more.is_empty() {
                return reach;
            }
            cleared.extend(more);
            cleared.sort_by_key(|c| (c.0, c.1));
        }
    }
    /// The boulders `d`-pushable from a cell of `reach`: (boulder index, way, the player's cell and elevation as he stands to push).
    fn pushes(&self, boulders: &[Cell], cleared: &[Cell], reach: &HashSet<(Cell, u8)>) -> Vec<(usize, Cell, (Cell, u8))> {
        let m = self.map();
        let walls = self.walls(boulders, cleared);
        let mut out = Vec::new();
        for (i, &b) in boulders.iter().enumerate() {
            for d in DIRS {
                let from = b.offset(Cell(-d.0, -d.1));
                let to = b.offset(d);
                // A boulder is on the player's own level (the objects of one floor share their elevation).
                let Some(&(_, e)) = reach.iter().find(|(c, _)| *c == from) else { continue };
                if walls.contains(&to) || self.forbid.contains(&to) || m.behavior(to) == 0x60 || !m.in_bounds(to) {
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
        self.plan_from_any_way_in(world, goal).map(|(_, plan)| plan.len())
    }
    /// `solve_from_any_way_in`, with the way in that was used and the pushes made, each (the boulder's cell, the way it is pushed).
    pub fn plan_from_any_way_in(&self, world: &World, goal: &dyn Fn(&Floor, &[Cell], &HashSet<(Cell, u8)>) -> bool) -> Option<(Cell, Vec<(Cell, Cell)>)> {
        // Every warp of the floor is a way in (the floors above and below, and the outdoors, each lead to it).
        let mut seen = HashSet::new();
        for w in &self.map().warps {
            let from = entrance(world, &self.id, w.at);
            if seen.insert(from) {
                if let Some(plan) = self.plan(from, goal) {
                    return Some((from, plan));
                }
            }
        }
        None
    }
    /// One boulder alone, pushed to `target`: the player (at `p` on level `e`) walks and pushes, every other boulder (`boulders` but index `i`) is a
    /// wall that stays where it is. A breadth-first search over the boulder's cell and the region the player can reach, so it is small whatever the
    /// number of boulders. Returns the pushes made and where the player stands after the last one (the cell the boulder left, and his level).
    /// `fixed` are more walls that stay where they are (the rocks, trees and items he has not cleared). The boulder is never pushed onto a hole
    /// (MB_FALL_WARP): it would fall through (HandleBoulderFallThroughHole).
    fn push_one(&self, boulders: &[Cell], fixed: &[Cell], i: usize, p: Cell, e: u8, target: Cell) -> Option<(usize, Cell, u8)> {
        let m = self.map();
        let mut others: Vec<Cell> = boulders.iter().enumerate().filter(|(j, _)| *j != i).map(|(_, c)| *c).collect();
        others.extend_from_slice(fixed);
        let mut seen: HashSet<(Cell, (Cell, u8))> = HashSet::new();
        let mut queue: VecDeque<(Cell, Cell, u8, usize)> = VecDeque::new();
        queue.push_back((boulders[i], p, e, 0));
        let mut expanded = 0usize;
        while let Some((b, p, e, n)) = queue.pop_front() {
            let mut all = others.clone();
            all.push(b);
            let reach = self.reach(&all, p, e);
            let region = *reach.iter().min_by_key(|(c, e)| (c.0, c.1, *e)).unwrap();
            if !seen.insert((b, region)) {
                continue;
            }
            if b == target {
                return Some((n, p, e));
            }
            expanded += 1;
            assert!(expanded < 400_000, "the search is too large for {}", self.id);
            for d in DIRS {
                let from = b.offset(Cell(-d.0, -d.1));
                let to = b.offset(d);
                let Some(&(_, se)) = reach.iter().find(|(c, _)| *c == from) else { continue };
                if others.contains(&to) || self.forbid.contains(&to) || m.behavior(to) == 0x60 || m.behavior(to) == MB_FALL_WARP || !m.in_bounds(to) {
                    continue;
                }
                if collision(&self.world, &self.id, b, se, d) != Collision::None {
                    continue;
                }
                // He stands where the boulder was.
                queue.push_back((to, b, e_or(se, m.elevation(b)), n + 1));
            }
        }
        None
    }
    /// Whether one boulder alone can be pushed onto `target` by the player who comes in at `from` (`push_one`: every other boulder a wall that stays
    /// where it is). The rocks, trees and items he can clear before the first push are gone (`reach_clearing`), and the rest stay where they stand.
    /// Such a plan is a plan of the floor's own rules, so a switch this reaches can be pressed; the search is small whatever the number of boulders.
    pub fn one_boulder_reaches(&self, from: Cell, target: Cell) -> bool {
        let (boulders, p, e) = self.start(from);
        let mut cleared = Vec::new();
        self.reach_clearing(&boulders, &mut cleared, p, e);
        let standing: Vec<Cell> = self.breakable.iter().map(|b| b.0).filter(|c| !cleared.contains(c)).collect();
        (0..boulders.len()).any(|i| self.push_one(&boulders, &standing, i, p, e, target).is_some())
    }
    /// Every boulder onto its own floor switch (MB_STRENGTH_BUTTON), by this rule: the boulders are pushed one at a time, each to a switch, the others
    /// being walls, and a boulder that rests on a switch is not moved again. Which boulder goes to which switch, and in what order, is found by trying
    /// them depth first (at most 7! orders for seven), taking back a choice after which no later boulder can be pushed to a free switch. Returns, in the
    /// order they are done, (boulder index in the map's object table order, its switch, the pushes it took); None when no order does it.
    pub fn plug_switches_one_at_a_time(&self, from: Cell) -> Option<Vec<(usize, Cell, usize)>> {
        assert!(self.breakable.is_empty(), "{}: this search does not clear rocks, trees or items", self.id);
        let (boulders, p, e) = self.start(from);
        let mut switches = buttons(self.map());
        switches.sort_by_key(|c| (c.0, c.1));
        if switches.len() != boulders.len() {
            return None;
        }
        self.plug_rest(&boulders, p, e, &mut vec![false; boulders.len()], &switches, &mut Vec::new())
    }
    fn plug_rest(&self, boulders: &[Cell], p: Cell, e: u8, placed: &mut Vec<bool>, free: &[Cell], done: &mut Vec<(usize, Cell, usize)>) -> Option<Vec<(usize, Cell, usize)>> {
        if free.is_empty() {
            return Some(done.clone());
        }
        for i in 0..boulders.len() {
            if placed[i] {
                continue;
            }
            for (k, &target) in free.iter().enumerate() {
                let Some((n, stand, se)) = self.push_one(boulders, &[], i, p, e, target) else { continue };
                let mut next = boulders.to_vec();
                next[i] = target;
                let rest: Vec<Cell> = free.iter().enumerate().filter(|(j, _)| *j != k).map(|(_, c)| *c).collect();
                placed[i] = true;
                done.push((i, target, n));
                if let Some(plan) = self.plug_rest(&next, stand, se, placed, &rest, done) {
                    return Some(plan);
                }
                done.pop();
                placed[i] = false;
            }
        }
        None
    }
    pub fn solve(&self, from: Cell, goal: &dyn Fn(&Floor, &[Cell], &HashSet<(Cell, u8)>) -> bool) -> Option<usize> {
        self.plan(from, goal).map(|p| p.len())
    }
    /// `solve`, returning the pushes of the first position that satisfies `goal`, each (the boulder's cell before it, the way it is pushed).
    pub fn plan(&self, from: Cell, goal: &dyn Fn(&Floor, &[Cell], &HashSet<(Cell, u8)>) -> bool) -> Option<Vec<(Cell, Cell)>> {
        let (boulders, p, e) = self.start(from);
        let mut seen: HashSet<Stand> = HashSet::new();
        let mut queue: VecDeque<(Vec<Cell>, Vec<Cell>, Cell, u8, Vec<(Cell, Cell)>)> = VecDeque::new();
        queue.push_back((boulders, Vec::new(), p, e, Vec::new()));
        let mut expanded = 0usize;
        while let Some((boulders, mut cleared, p, e, made)) = queue.pop_front() {
            let reach = self.reach_clearing(&boulders, &mut cleared, p, e);
            let mut sorted = boulders.clone();
            sorted.sort_by_key(|c| (c.0, c.1));
            let region = *reach.iter().min_by_key(|(c, e)| (c.0, c.1, *e)).unwrap();
            if !seen.insert(Stand { boulders: sorted, cleared: cleared.clone(), region }) {
                continue;
            }
            if goal(self, &boulders, &reach) {
                return Some(made);
            }
            expanded += 1;
            assert!(expanded < 400_000, "the search is too large for {}", self.id);
            for (i, d, (stand, se)) in self.pushes(&boulders, &cleared, &reach) {
                let to = boulders[i].offset(d);
                let mut next = boulders.clone();
                if self.map().behavior(to) == MB_FALL_WARP {
                    next.remove(i);
                } else {
                    next[i] = to;
                }
                // He stands where the boulder was.
                let _ = stand;
                let mut then = made.clone();
                then.push((boulders[i], d));
                queue.push_back((next, cleared.clone(), boulders[i], e_or(se, self.map().elevation(boulders[i])), then));
            }
        }
        None
    }
}

/// The floor as the game plays it: the people of the floor are the field's own (`Actors`, loaded from the importer's real `Data`, with the floor's boulders
/// among them); the player is `Game`, with STRENGTH on. A key into a boulder begins the push (`Game::push_boulder`), the field's `Actors::push_boulder`
/// walks the boulder its stride, `boulders_through_holes` and `advance_falls` take one that rests on a hole, and `Actors::sync` is what the world's
/// people (the player's collision) are made from, as the field does each frame.
pub struct Real {
    pub world: World,
    pub game: Game,
    pub actors: crate::actors::Actors,
    state: crate::core::State,
    scripts: crate::field::Data,
    id: String,
}

fn press(g: &mut Game, w: &World, d: Cell) {
    g.tick(w, Input { direction: Some(d), run: false, interact: false });
    settle(g, w);
}

fn settle(g: &mut Game, w: &World) {
    for _ in 0..200 {
        if !g.busy() {
            return;
        }
        g.tick(w, Input::default());
    }
    panic!("the player is still busy after 200 frames");
}

impl Real {
    pub fn new(floor: &Floor, world: &World, from: Cell) -> Self {
        use crate::actors::{Actors, Data};
        let (data, scripts, core) = (Data::source(), crate::field::Data::source(), crate::core::Data::source());
        let state = crate::core::State::new(&core, 5, 6);
        let mut w = world.clone();
        // The map's people as the field loads them, then the floor's own boulders in place of the map's: the rocks, trees and item balls are the player's to
        // clear with his moves and the scripts (ROCK SMASH, CUT, the pick-up), which are not ticks: the plan clears each as soon as he can reach it, so here they
        // are out of the way from the start, and the walks and pushes are the game's.
        let mut actors = Actors::default();
        actors.load(&data, &floor.id, &state, &[]).unwrap_or_else(|e| panic!("{}: the floor's people do not load: {e}", floor.id));
        let template = data.maps[&floor.id].objects.iter().find(|o| crate::mew_truck::is_pushable_script(&o.script)).cloned().unwrap_or_else(|| panic!("{}: the floor has no boulder", floor.id));
        let gone: Vec<Cell> = floor.breakable.iter().map(|b| b.0).collect();
        actors.actors.retain(|a| !crate::mew_truck::is_pushable_script(&a.object.script) && !gone.contains(&a.at));
        let first = actors.actors.iter().map(|a| a.object.local_id).max().unwrap_or(0) + 1;
        for (i, (c, e)) in floor.boulders.iter().enumerate() {
            let mut object = template.clone();
            object.at = *c;
            object.elevation = *e;
            object.local_id = first + i as u16;
            actors.push_actor(object, true, true);
        }
        actors.sync(&mut w, &state);
        let mut game = Game::new(&w, &floor.id);
        game.position = from;
        game.elevation = floor.start(from).2;
        game.strength = true;
        Real { world: w, game, actors, state, scripts, id: floor.id.clone() }
    }
    /// One key press as the player makes it: a press that only turns him is pressed again.
    fn step(g: &mut Game, w: &World, d: Cell) {
        let (before, facing) = (g.position, g.facing);
        press(g, w, d);
        if g.position == before && facing != d && g.pending_push.is_none() {
            press(g, w, d);
        }
    }
    /// The keys that walk him from where he stands to a cell `done` accepts (or off the floor through a warp), by a breadth-first search over the
    /// game's own states (each key a real `tick`); None when there is no way.
    pub fn walk(&self, done: &dyn Fn(&Game) -> bool) -> Option<Vec<Cell>> {
        // A state is the map too: a warp's arrival on another map is not a cell of this floor.
        let mut seen: HashSet<(String, Cell, u8)> = HashSet::new();
        let mut queue: VecDeque<(Game, Vec<Cell>)> = VecDeque::new();
        seen.insert((self.game.map.clone(), self.game.position, self.game.elevation));
        queue.push_back((self.game.clone(), Vec::new()));
        while let Some((g, keys)) = queue.pop_front() {
            if done(&g) {
                return Some(keys);
            }
            if g.map != self.id {
                continue;
            }
            for d in DIRS {
                let mut n = g.clone();
                Self::step(&mut n, &self.world, d);
                if n.pending_push.take().is_some() || (n.position == g.position && n.map == g.map) {
                    continue;
                }
                if seen.insert((n.map.clone(), n.position, n.elevation)) {
                    let mut k = keys.clone();
                    k.push(d);
                    queue.push_back((n, k));
                }
            }
        }
        None
    }
    pub fn press_keys(&mut self, keys: &[Cell]) {
        for d in keys {
            Self::step(&mut self.game, &self.world, *d);
            self.game.pending_push = None;
        }
    }
    /// Walks to the cell behind the boulder at `at` and pushes it the way `d`: the key into the boulder begins the push (`Game::push_boulder`), the field's
    /// `Actors::push_boulder` walks the boulder its stride (`PUSH_FRAMES`, each frame the game's and the field's tick), one at rest on a hole falls through
    /// (`boulders_through_holes`, `advance_falls`), and the world's people are made again from the field's (`Actors::sync`). Returns the cell of the boulder
    /// that went down a hole, if one did. Panics with the reason when he cannot push, or when the field has no boulder at rest where he pushes.
    pub fn push(&mut self, at: Cell, d: Cell) -> Option<Cell> {
        let stand = at.offset(Cell(-d.0, -d.1));
        let keys = self.walk(&|g| g.map == self.id && g.position == stand).unwrap_or_else(|| panic!("{}: no way to {stand:?} to push the boulder at {at:?} {d:?}, from {:?}", self.id, self.game.position));
        self.press_keys(&keys);
        // The key into the boulder begins the push in the tick it is pressed; when the game only turns him on the spot first (`turn_ticks`, he is busy
        // and no push is begun), the turn is waited out and the key is pressed again.
        let key = Input { direction: Some(d), run: false, interact: false };
        self.game.tick(&self.world, key);
        if self.game.pending_push.is_none() && self.game.busy() {
            settle(&mut self.game, &self.world);
            self.game.tick(&self.world, key);
        }
        let (cell, way) = self.game.pending_push.take().unwrap_or_else(|| panic!("{}: the key {d:?} at {stand:?} did not begin a push of the boulder at {at:?}", self.id));
        assert_eq!((cell, way), (at, d), "{}: the push begun is not the one planned", self.id);
        assert!(self.actors.push_boulder(cell, way), "{}: the field has no boulder at rest on {cell:?} to push {way:?}", self.id);
        let before: Vec<u16> = self.boulder_ids();
        for _ in 0..crate::strength::PUSH_FRAMES + 2 {
            self.game.tick(&self.world, Input::default());
            self.actors.tick(&self.scripts, &mut self.game, &crate::actors::Around { world: &self.world, frozen: false, selected: 0 }).unwrap_or_else(|e| panic!("{}: the field's people stopped: {e}", self.id));
        }
        self.actors.boulders_through_holes(&self.world, &mut self.state);
        for _ in 0..crate::actors::BOULDER_FALL_FRAMES {
            self.actors.advance_falls(&mut self.world);
        }
        self.actors.sync(&mut self.world, &self.state);
        settle(&mut self.game, &self.world);
        let after = self.boulder_ids();
        let gone: Vec<u16> = before.iter().copied().filter(|id| !after.contains(id)).collect();
        assert!(gone.len() <= 1, "{}: one push takes at most one boulder down", self.id);
        gone.first().map(|id| self.actors.actors.iter().find(|a| a.object.local_id == *id).expect("the fallen boulder is still among the field's people").at)
    }
    fn boulder_ids(&self) -> Vec<u16> {
        self.actors.actors.iter().filter(|a| a.present && crate::mew_truck::is_pushable_script(&a.object.script)).map(|a| a.object.local_id).collect()
    }
    /// The cells the boulders stand on, sorted.
    pub fn boulder_cells(&self) -> Vec<Cell> {
        let mut cells: Vec<Cell> = self.actors.actors.iter().filter(|a| a.present && crate::mew_truck::is_pushable_script(&a.object.script)).map(|a| a.at).collect();
        cells.sort_by_key(|c| (c.1, c.0));
        cells
    }
    pub fn boulders(&self) -> usize {
        self.boulder_ids().len()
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

//! The smoke's boulders (0.19.0, Seafoam Islands): the keys to press from where the player stands to push one boulder of the room onto a
//! hole (MB_FALL_WARP), as a player does it, by walking into the boulder from behind. A search over the boulder's cell and the cell
//! the player is left on after each push (a Sokoban of one stone), shortest in presses; the room's other boulders and people are walls,
//! and so are the holes and the water for the player (a step on a hole is a fall, a step into the water needs SURF's jump).
//! The plan is asked for again on every frame, from the room as it stands, so a push that is still under way or a boulder that is
//! sinking changes nothing.
use firered_native_prototype::{Cell, EAST, MB_FALL_WARP, MB_STRENGTH_BUTTON, Map, NORTH, SOUTH, WEST, World, surfable_behavior};
use std::collections::{HashMap, HashSet, VecDeque};

/// MB_CAVE_DOOR: a boulder is not pushed onto it (strength.rs).
const MB_CAVE_DOOR: u16 = 0x60;
const DIRECTIONS: [Cell; 4] = [NORTH, SOUTH, WEST, EAST];

/// The presses (a way each, walking or pushing) that take the player at `player` to a push that drops a boulder of `map` into a hole; None
/// when no boulder is left that can be.
pub(super) fn plan(world: &World, map: &str, player: Cell) -> Option<Vec<Cell>> {
    let m = world.map(map);
    let boulders: Vec<Cell> = m.npcs.iter().filter(|n| n.pushable() && !n.invisible && n.leaving.is_none() && !is_goal(m, n.at)).map(|n| n.at).collect();
    let mut best: Option<Vec<Cell>> = None;
    for b in boulders {
        if let Some(p) = push_one(m, player, b) {
            if best.as_ref().is_none_or(|x| p.len() < x.len()) {
                best = Some(p);
            }
        }
    }
    best
}

/// Where a boulder is meant to go: a hole (the Seafoam Islands) or a floor switch (Victory Road, 0.21.0).
fn is_goal(m: &Map, c: Cell) -> bool {
    matches!(m.behavior(c), MB_FALL_WARP | MB_STRENGTH_BUTTON)
}

/// Whether the player may stand on the cell with the boulder at `b` (a wall for him) and the room's other objects where they are.
fn free_for_player(m: &Map, b: Cell, c: Cell) -> bool {
    m.in_bounds(c) && m.terrain_walkable(c) && c != b && m.behavior(c) != MB_FALL_WARP && !surfable_behavior(m.behavior(c)) && !m.npcs.iter().any(|n| !n.invisible && n.at != b && n.claims(c))
}

/// Whether the boulder at `b` may be pushed onto `t`.
fn free_for_boulder(m: &Map, b: Cell, t: Cell) -> bool {
    m.in_bounds(t) && m.terrain_walkable(t) && m.behavior(t) != MB_CAVE_DOOR && !surfable_behavior(m.behavior(t)) && !m.npcs.iter().any(|n| !n.invisible && n.at != b && n.claims(t))
}

fn push_one(m: &Map, player: Cell, start: Cell) -> Option<Vec<Cell>> {
    // A node is (boulder, player); the player stands where the last push left him (the boulder's cell before it).
    type Node = (Cell, Cell);
    let mut parent: HashMap<Node, (Node, Vec<Cell>)> = HashMap::new();
    let mut seen: HashSet<Node> = HashSet::from([(start, player)]);
    let mut queue: VecDeque<Node> = VecDeque::from([(start, player)]);
    while let Some((b, p)) = queue.pop_front() {
        // Where the player can walk to from `p` with the boulder at `b`, and the way (the walk's last way is the one to each cell).
        let mut way: HashMap<Cell, (Cell, Cell)> = HashMap::new();
        let mut flood = VecDeque::from([p]);
        let mut reached: HashSet<Cell> = HashSet::from([p]);
        while let Some(c) = flood.pop_front() {
            for d in DIRECTIONS {
                let n = c.offset(d);
                if reached.contains(&n) || !free_for_player(m, b, n) {
                    continue;
                }
                reached.insert(n);
                way.insert(n, (c, d));
                flood.push_back(n);
            }
        }
        for behind in reached.iter().copied() {
            for d in DIRECTIONS {
                if behind.offset(d) != b {
                    continue;
                }
                let t = b.offset(d);
                if !free_for_boulder(m, b, t) {
                    continue;
                }
                // The walk from `p` to `behind`, then the push.
                let mut walk = Vec::new();
                let mut at = behind;
                while at != p {
                    let (from, step) = way[&at];
                    walk.push(step);
                    at = from;
                }
                walk.reverse();
                walk.push(d);
                if is_goal(m, t) {
                    // Done: the whole way from the start.
                    let mut presses = walk;
                    let mut node = (b, p);
                    while let Some((before, moves)) = parent.get(&node) {
                        let mut all = moves.clone();
                        all.extend(presses);
                        presses = all;
                        node = *before;
                    }
                    return Some(presses);
                }
                let next = (t, b);
                if seen.insert(next) {
                    parent.insert(next, ((b, p), walk));
                    queue.push_back(next);
                }
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    /// On the Seafoam Islands' 1F a boulder can be pushed into a hole, and the presses are ways the player can take: following them one
    /// at a time (a walk is a step, a push moves the boulder with him) ends with a boulder on a hole.
    #[test]
    fn a_boulder_of_the_seafoam_islands_1f_goes_into_a_hole() {
        // The imported world as it is, with every boulder: `World::load` leaves out an object FireRed hides behind a flag (free play), and the smoke
        // plays the story's own people, whose boulders the 1F shows until they are sunk.
        let world: World = serde_json::from_str(&std::fs::read_to_string(firered_native_prototype::game_data("world.json")).unwrap()).unwrap();
        let m = world.map("seafoam_islands_1f");
        let start = m.warps.iter().find(|w| w.map == "route20").map(|w| w.at).expect("the way in from Route 20");
        let presses = plan(&world, "seafoam_islands_1f", start).expect("a way to drop a boulder through a hole");
        assert!(!presses.is_empty());
        // Walk it: a press into a boulder pushes it, any other press is a step.
        let mut boulders: Vec<Cell> = m.npcs.iter().filter(|n| n.pushable() && !n.invisible).map(|n| n.at).collect();
        let mut at = start;
        for d in &presses {
            let next = at.offset(*d);
            if let Some(i) = boulders.iter().position(|b| *b == next) {
                boulders[i] = next.offset(*d);
            }
            at = next;
        }
        assert!(boulders.iter().any(|b| m.behavior(*b) == MB_FALL_WARP), "a boulder is on a hole: {boulders:?}");
    }
}

//! The smoke's boulders (0.19.0, Seafoam Islands): the keys to press from where the player stands to push one boulder of the room onto a
//! hole (MB_FALL_WARP), as a player does it, by walking into the boulder from behind. A search over the boulder's cell and the cell
//! the player is left on after each push (a Sokoban of one stone), shortest in presses; the room's other boulders and people are walls,
//! and so are the holes and the water for the player (a step on a hole is a fall, a step into the water needs SURF's jump).
//! The plan is asked for again on every frame, from the room as it stands, so a push that is still under way or a boulder that is
//! sinking changes nothing.
use firered_native_prototype::route::{At, route};
use firered_native_prototype::{Cell, EAST, MB_FALL_WARP, MB_STRENGTH_BUTTON, Map, NORTH, SOUTH, WEST, World, surfable_behavior};
use std::collections::{HashMap, HashSet, VecDeque};

/// MB_CAVE_DOOR: a boulder is not pushed onto it (strength.rs).
const MB_CAVE_DOOR: u16 = 0x60;
const DIRECTIONS: [Cell; 4] = [NORTH, SOUTH, WEST, EAST];

/// The presses (a way each, walking or pushing) that take the player at `player` to a push that drops a boulder of `map` into a hole; None
/// when no boulder is left that can be.
pub fn plan(world: &World, map: &str, player: Cell) -> Option<Vec<Cell>> {
    let m = world.map(map);
    let boulders: Vec<Cell> = m.npcs.iter().filter(|n| n.pushable() && !n.invisible && n.leaving.is_none() && !is_goal(m, n.at)).map(|n| n.at).collect();
    // Where as many boulders wait as there are free floor switches (the Tanoby Key's seven), which boulder goes to which switch matters: the nearest switch
    // first leaves the sixth boulder with no push (P07, the test of this file). Each boulder is pushed to a switch of its own choosing, depth first, as
    // `Floor::plug_switches_one_at_a_time` does (a boulder on a switch is a wall for the rest); the presses of the first push of the order found.
    let free = free_switches(m);
    if boulders.len() > 1 && free.len() == boulders.len() {
        if let Some(presses) = plug(m, player, &free, &mut HashSet::new()) {
            return Some(presses);
        }
    }
    let mut best: Option<Vec<Cell>> = None;
    for b in &boulders {
        if let Some(p) = push_one(m, player, *b, None) {
            if best.as_ref().is_none_or(|x| p.len() < x.len()) {
                best = Some(p);
            }
        }
    }
    best.or_else(|| push_many(m, player, &boulders, None))
}

/// The floor switches no boulder stands on.
fn free_switches(m: &Map) -> Vec<Cell> {
    let mut out: Vec<Cell> = (0..m.height() as i32).flat_map(|z| (0..m.width() as i32).map(move |x| Cell(x, z))).filter(|c| m.behavior(*c) == MB_STRENGTH_BUTTON && !m.npcs.iter().any(|n| n.pushable() && !n.invisible && n.at == *c)).collect();
    out.sort_by_key(|c| (c.0, c.1));
    out
}

/// The room after `presses` from `player` (a press into a boulder pushes it) and where the player stands.
fn replay(m: &Map, player: Cell, presses: &[Cell]) -> (Map, Cell) {
    let mut after = m.clone();
    let mut here = player;
    for d in presses {
        let next = here.offset(*d);
        if let Some(b) = after.npcs.iter_mut().find(|n| n.pushable() && !n.invisible && n.at == next) {
            b.at = next.offset(*d);
        }
        here = next;
    }
    (after, here)
}

/// The presses of the first push of an order that puts every waiting boulder on one of the free switches `free`, each boulder pushed to a switch alone (the
/// others walls); None when no order does. `failed` remembers the positions from which none does.
fn plug(m: &Map, player: Cell, free: &[Cell], failed: &mut HashSet<(Vec<Cell>, Cell)>) -> Option<Vec<Cell>> {
    if free.is_empty() {
        return Some(Vec::new());
    }
    let mut key: Vec<Cell> = m.npcs.iter().filter(|n| n.pushable() && !n.invisible).map(|n| n.at).collect();
    key.sort_by_key(|c| (c.0, c.1));
    if failed.contains(&(key.clone(), player)) {
        return None;
    }
    let waiting: Vec<Cell> = m.npcs.iter().filter(|n| n.pushable() && !n.invisible && n.leaving.is_none() && !is_goal(m, n.at)).map(|n| n.at).collect();
    for b in waiting {
        for (k, target) in free.iter().enumerate() {
            let Some(presses) = push_one(m, player, b, Some(*target)) else { continue };
            let (after, end) = replay(m, player, &presses);
            let rest: Vec<Cell> = free.iter().enumerate().filter(|(j, _)| *j != k).map(|(_, c)| *c).collect();
            if plug(&after, end, &rest, failed).is_some() {
                return Some(presses);
            }
        }
    }
    failed.insert((key, player));
    None
}

/// The pushes that open the way from `player` to `target` on `map` when boulders shut it (S03.1 planned, Mt. Ember: MtEmber_Exterior's
/// boulders at (22, 45) and (17, 46) stand between the way in from Kindle Road and the summit path's door at (14, 24), and MtEmber_Summit's
/// four around (9, 11) between its door and MOLTRES at (9, 6); FireRed's own object_events, PUSHABLE_BOULDER). The presses end with the
/// last push; the walk on is `route`'s. None when the way is open already or no pushes open it.
pub fn clear(world: &World, map: &str, player: Cell, target: Cell) -> Option<Vec<Cell>> {
    let m = world.map(map);
    let boulders: Vec<Cell> = m.npcs.iter().filter(|n| n.pushable() && !n.invisible && n.leaving.is_none()).map(|n| n.at).collect();
    push_many(m, player, &boulders, Some(target))
}

/// How many (boulders, player) places `push_many` looks at before it gives up.
const PUSH_MANY_NODES: usize = 20_000;

/// The plan when no boulder goes into a hole while the others stand still: a search over where all the room's boulders stand, so one is
/// pushed aside first (K16.6, the Seafoam Islands' B3F: the boulder at (12, 16) reaches the hole at (9, 18) only from (9, 17), pushed from
/// (9, 16), where another boulder stands, and the way to it is behind a third at (13, 16)). A boulder that goes down a hole is gone from
/// the room (HandleBoulderFallThroughHole); the plan ends with the first that does. With `aim` Some (`clear`), the plan ends instead with the
/// first push after which the player walks to that cell, and no walk of it steps onto a warp (it would leave the room).
fn push_many(m: &Map, player: Cell, start: &[Cell], aim: Option<Cell>) -> Option<Vec<Cell>> {
    type Node = (Vec<Cell>, Cell);
    let mut first = start.to_vec();
    first.sort_by_key(|c| (c.1, c.0));
    let first: Node = (first, player);
    // The room's other objects stand where they are (a boulder on a switch, one being pushed, anyone else).
    let still = |c: Cell| m.npcs.iter().any(|n| !n.invisible && !fallen(m, n) && !(n.leaving.is_none() && start.contains(&n.at) && n.pushable()) && n.claims(c));
    let open = |c: Cell| m.in_bounds(c) && m.terrain_walkable(c) && !surfable_behavior(m.behavior(c)) && !still(c);
    let mut parent: HashMap<Node, (Node, Vec<Cell>)> = HashMap::new();
    let mut seen: HashSet<Node> = HashSet::from([first.clone()]);
    let mut queue: VecDeque<Node> = VecDeque::from([first]);
    while let Some((bs, p)) = queue.pop_front() {
        if seen.len() > PUSH_MANY_NODES {
            return None;
        }
        let mut way: HashMap<Cell, (Cell, Cell)> = HashMap::new();
        let mut flood = VecDeque::from([p]);
        let mut reached: HashSet<Cell> = HashSet::from([p]);
        while let Some(c) = flood.pop_front() {
            for d in DIRECTIONS {
                let n = c.offset(d);
                if reached.contains(&n) || !open(n) || m.behavior(n) == MB_FALL_WARP || bs.contains(&n) || !heights_meet(m, c, n) || (aim.is_some() && m.warp_taken_at(n).is_some()) {
                    continue;
                }
                reached.insert(n);
                way.insert(n, (c, d));
                flood.push_back(n);
            }
        }
        if let Some(goal) = aim {
            if reached.contains(&goal) {
                let presses = pushes_to(&parent, (bs, p), Vec::new());
                return (!presses.is_empty()).then_some(presses);
            }
        }
        for behind in reached.iter().copied() {
            for d in DIRECTIONS {
                let b = behind.offset(d);
                let t = b.offset(d);
                if !bs.contains(&b) || !open(t) || m.behavior(t) == MB_CAVE_DOOR || bs.contains(&t) || !heights_meet(m, behind, b) || !heights_meet(m, b, t) {
                    continue;
                }
                let mut walk = Vec::new();
                let mut at = behind;
                while at != p {
                    let (from, step) = way[&at];
                    walk.push(step);
                    at = from;
                }
                walk.reverse();
                walk.push(d);
                if aim.is_none() && is_goal(m, t) {
                    return Some(pushes_to(&parent, (bs.clone(), p), walk));
                }
                let mut moved: Vec<Cell> = bs.iter().map(|x| if *x == b { t } else { *x }).collect();
                moved.sort_by_key(|c| (c.1, c.0));
                let next = (moved, b);
                if seen.insert(next.clone()) {
                    parent.insert(next.clone(), ((bs.clone(), p), walk));
                    queue.push_back(next);
                }
            }
        }
    }
    None
}

/// The presses from `push_many`'s first place to `node`, then `last`.
#[allow(clippy::type_complexity)]
fn pushes_to(parent: &HashMap<(Vec<Cell>, Cell), ((Vec<Cell>, Cell), Vec<Cell>)>, node: (Vec<Cell>, Cell), last: Vec<Cell>) -> Vec<Cell> {
    let mut presses = last;
    let mut node = node;
    while let Some((before, moves)) = parent.get(&node) {
        let mut all = moves.clone();
        all.extend(presses);
        presses = all;
        node = before.clone();
    }
    presses
}

/// A boulder of the world's copy of the room standing on a hole has gone down it (HandleBoulderFallThroughHole): the copy keeps it there
/// while no script runs (story_smoke_volcano.rs boulders_in), but it is no wall and the hole takes the next one.
fn fallen(m: &Map, n: &firered_native_prototype::Npc) -> bool {
    n.pushable() && m.behavior(n.at) == MB_FALL_WARP
}

/// Where the player can stand on `map` to push one of its boulders into a hole (a `plan` from there), the nearest by the way from `from`,
/// through other maps if need be: on the Seafoam Islands' B1F the boulder at (22, 8) stands in a part of the floor that the ladder from
/// the 1F's east room does not reach, so the way to it goes up and down again (FireRed's own floors: SeafoamIslands_B1F's layout). None when
/// no boulder is left that a hole takes from a cell beside it.
pub fn spot(world: &World, map: &str, from: &At) -> Option<Cell> {
    let m = world.map(map);
    let mut best: Option<(usize, Cell)> = None;
    for b in m.npcs.iter().filter(|n| n.pushable() && !n.invisible && n.leaving.is_none() && !is_goal(m, n.at)).map(|n| n.at) {
        for d in DIRECTIONS {
            let c = b.offset(d);
            if !free_for_player(m, b, c) || plan(world, map, c).is_none() {
                continue;
            }
            if let Some(way) = route(world, from, map, Some(c)) {
                if best.is_none_or(|(n, _)| way.len() < n) {
                    best = Some((way.len(), c));
                }
            }
        }
    }
    best.map(|(_, c)| c)
}

/// Where a boulder is meant to go: a hole (the Seafoam Islands) or a floor switch (Victory Road, 0.21.0).
fn is_goal(m: &Map, c: Cell) -> bool {
    matches!(m.behavior(c), MB_FALL_WARP | MB_STRENGTH_BUTTON)
}

/// Whether the player may stand on the cell with the boulder at `b` (a wall for him) and the room's other objects where they are.
fn free_for_player(m: &Map, b: Cell, c: Cell) -> bool {
    free_for_player_from(m, b, b, c)
}

/// `free_for_player` for the boulder now at `b` that the room's table still holds at `origin` (a boulder pushed more than once leaves its first cell):
/// the object at `origin` is that boulder, no wall where it stood.
fn free_for_player_from(m: &Map, b: Cell, origin: Cell, c: Cell) -> bool {
    m.in_bounds(c) && m.terrain_walkable(c) && c != b && m.behavior(c) != MB_FALL_WARP && !surfable_behavior(m.behavior(c)) && !m.npcs.iter().any(|n| !n.invisible && n.at != origin && !fallen(m, n) && n.claims(c))
}

/// IsElevationMismatchAt (pokefirered src/event_object_movement.c 8346-8362, asked by GetCollisionAtCoords 4839 before any object): one
/// standing at his cell's height (ObjectEventUpdateElevation) cannot step onto a cell of another; height 0 goes anywhere, and a cell of
/// 0 or 15 takes anyone. The player's walk, the push (his step into the boulder's cell) and the boulder's step all ask it (K16.5, the
/// Seafoam Islands' B2F: from (21, 10), height 4, the plan walked north onto the height-3 floor by the boulder and he stood).
fn heights_meet(m: &Map, from: Cell, to: Cell) -> bool {
    let (z, e) = (m.elevation(from), m.elevation(to));
    z == 0 || z == 15 || e == 0 || e == 15 || z == e
}

/// Whether the boulder at `b` may be pushed onto `t`.
fn free_for_boulder(m: &Map, origin: Cell, t: Cell) -> bool {
    m.in_bounds(t) && m.terrain_walkable(t) && m.behavior(t) != MB_CAVE_DOOR && !surfable_behavior(m.behavior(t)) && !m.npcs.iter().any(|n| !n.invisible && n.at != origin && !fallen(m, n) && n.claims(t))
}

/// `aim`: the switch the boulder is to rest on (it may be pushed over others on the way); None, the first goal it reaches.
fn push_one(m: &Map, player: Cell, start: Cell, aim: Option<Cell>) -> Option<Vec<Cell>> {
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
                if reached.contains(&n) || !free_for_player_from(m, b, start, n) || !heights_meet(m, c, n) {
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
                if !free_for_boulder(m, start, t) || !heights_meet(m, behind, b) || !heights_meet(m, b, t) {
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
                if aim.map_or_else(|| is_goal(m, t), |a| t == a) {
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


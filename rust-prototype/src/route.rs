//! The way from one place to another over the whole world, by the game's own movement rules (0.10.0 S-3, Y-10: the
//! story smoke walks the story with it). A breadth-first search over (map, cell, elevation): each step is the one
//! `Game::update` would take for that direction, with the same `collision` (ledges jump two cells, doors are entered
//! from the south, people stand in the way), the same `World::destination` across map edges, and the same arrival
//! on a warp tile (`Game::arrive`: the warp's map and cell, a door's threshold cleared). Nothing here moves the player:
//! the caller presses the first direction and asks again, so people who walk are met as they stand.
use crate::{Cell, Collision, EAST, MB_STOP_SPINNING, is_slippery, NORTH, SOUTH, WEST, World, collision, spin_direction, step_elevation, surfable_behavior};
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
    step_by(world, at, d, None)
}

/// The item balls a way passes (`step_by`): the map and cell of each, in the order the way meets them.
type Passed = Vec<(String, Cell)>;

/// `collision`, where `balls` is Some: a cell only item balls stand on is a way (the walker takes the ball and walks on), and the ball
/// is written down. Anything else is `collision`'s.
fn collide(world: &World, map: &str, p: Cell, elevation: u8, d: Cell, balls: &mut Option<&mut Passed>) -> Collision {
    let c = collision(world, map, p, elevation, d);
    let Some(passed) = balls.as_deref_mut() else { return c };
    if c != Collision::Npc {
        return c;
    }
    let Some((to, q)) = world.destination(map, p.offset(d)) else { return c };
    let here = |n: &&crate::Npc| n.claims(q) && (elevation == 0 || n.elevation == 0 || n.elevation == elevation);
    let people: Vec<&crate::Npc> = world.map(&to).npcs.iter().filter(here).collect();
    if people.is_empty() || people.iter().any(|n| n.graphics != ITEM_BALL) {
        return c;
    }
    if !passed.iter().any(|(m, cell)| *m == to && *cell == q) {
        passed.push((to, q));
    }
    Collision::None
}

/// The graphics of an item ball (FireRed's OBJ_EVENT_GFX_ITEM_BALL): an object the player takes, after which it is gone.
const ITEM_BALL: &str = "OBJ_EVENT_GFX_ITEM_BALL";

/// `step`; with `balls` Some, over the cells item balls stand on too (`collide`), each one passed written down.
fn step_by(world: &World, at: &At, d: Cell, mut balls: Option<&mut Passed>) -> Option<At> {
    // TryArrowWarp (BUG-d65a974e, `Game::tick`): standing on a directional stairs, its own way takes its warp whatever lies beyond it.
    if let Some(w) = world.map(&at.map).stair_warp(at.cell, d) {
        return Some(warped(world, &at.map, w, at.elevation));
    }
    let c = collide(world, &at.map, at.cell, stepping(world, at), d, &mut balls);
    let distance = match c {
        Collision::None => 1,
        Collision::Ledge => 2,
        _ => return None,
    };
    let (map, to) = world.destination(&at.map, at.cell.offset(Cell(d.0 * distance, d.1 * distance)))?;
    if distance == 2 && !world.map(&map).walkable(to) {
        return None;
    }
    Some(spin(world, arrive(world, map, to, at.elevation, d), d, &mut balls))
}

/// `step` for a player who has SURF (0.19.0, the sea routes): the jump from land onto the water the Pokemon carries him on, and from the
/// water onto land (surf.rs `start_surf` and `stop_surfing`), are steps too: each is the elevation collision between a surfable cell and
/// a cell that is not (the land is height 3, the water 1). Anything else is `step`'s.
pub fn step_surfing(world: &World, at: &At, d: Cell) -> Option<At> {
    // A waterfall is no way for a walker who only sails (BUG-e63c5df0, P03): MB_WATERFALL pushes a surfer back south (surf.rs `current_direction`)
    // unless he climbs it with the HM's own prompt (`Act::Waterfall`, which walks to the fall's foot and presses A). The Icefall Cave's entrance has
    // one across its middle; the way to the back room (the Rockets, HM07 behind them) goes beside it.
    let on_fall = |a: &At| world.map(&a.map).behavior(a.cell) == crate::MB_WATERFALL;
    if let Some(next) = step(world, at, d) {
        // Down a fall is the current's own way (south); north is the climb.
        return if on_fall(&next) && d != SOUTH { None } else { Some(next) };
    }
    if collision(world, &at.map, at.cell, stepping(world, &at), d) != Collision::Elevation {
        return None;
    }
    let (map, to) = world.destination(&at.map, at.cell.offset(d))?;
    let (here, there) = (surfable_behavior(world.map(&at.map).behavior(at.cell)), surfable_behavior(world.map(&map).behavior(to)));
    if here == there || world.map(&map).warp_taken_at(to).is_some() {
        return None;
    }
    // CanStopSurfing (pokefirered src/field_player_avatar.c 597-611, surf.rs `stop_surfing`): the land is height 3 and no object of height
    // 0 or 3 stands on it. K19.1 on 6f111e8 (BUG-99b173c0): Route 23's MARSHBADGE guard at (10, 94) stands on the bank, and the way
    // climbed out onto him from (10, 95); the player pressed north at the guard until the watcher's 7200 frames ran out.
    // The jump onto the water starts only from the land's own height (surf.rs `facing`: game.elevation == LAND): a plateau at height 4 (Cerulean Cave's 1F, (29, 8) over (29, 7), P10) is no place to jump from.
    if !here && at.elevation != crate::surf::LAND {
        return None;
    }
    let m = world.map(&map);
    if here && (m.elevation(to) != crate::surf::LAND || m.npcs.iter().any(|n| n.claims(to) && (n.elevation == 0 || n.elevation == crate::surf::LAND))) {
        return None;
    }
    let e = m.elevation(to);
    Some(At { map, cell: to, elevation: if e != 0 && e != 15 { e } else { at.elevation } })
}

/// The spinner floor (the Rocket Hideout's B2F and B3F): a step that ends on a spinner tile carries the player on the way the tile
/// points, a step at a time, over any floor, until a wall or a person ends it or a stopping tile does (Game::entered_cell, spin_step).
/// With `balls` Some, an item ball does not end it (`collide`: the way where the walker has taken it).
fn spin(world: &World, at: At, moving: Cell, balls: &mut Option<&mut Passed>) -> At {
    let mut at = at;
    let first = world.map(&at.map).behavior(at.cell);
    // Ice (ForcedMovement_Slip, Game::spin_step): the step goes on the way it was going while the floor is ice, to the first cell that is not, or a wall or a person.
    let mut slip = spin_direction(first).is_none() && is_slippery(first);
    let mut d = match spin_direction(first) {
        Some(d) => d,
        None if slip => moving,
        None => return at,
    };
    for _ in 0..200 {
        if collide(world, &at.map, at.cell, stepping(world, &at), d, balls) != Collision::None {
            break;
        }
        let Some((map, to)) = world.destination(&at.map, at.cell.offset(d)) else { break };
        at = arrive(world, map, to, at.elevation, d);
        let b = world.map(&at.map).behavior(at.cell);
        if b == MB_STOP_SPINNING {
            break;
        }
        if let Some(next) = spin_direction(b) {
            d = next;
            slip = false;
        } else if is_slippery(b) {
            slip = true;
        } else if slip {
            break;
        }
    }
    at
}

/// Game::arrive and update_elevation: a step going `d` onto a warp tile takes the player to its warp, a directional stairs only its own way
/// (BUG-d65a974e, `Map::warp_taken_by`). A warp event fires on arrival only on a warp tile or on an exit mat's side cell (BL-3282, D-1106):
/// where a hole drops him is floor.
fn arrive(world: &World, map: String, cell: Cell, elevation: u8, d: Cell) -> At {
    match world.map(&map).warp_taken_by(cell, d) {
        Some(w) => warped(world, &map, w, elevation),
        None => at_cell(world, map, cell, elevation),
    }
}

/// Where the warp `w` of the map `from` puts the player, as `Game::arrive_at` does: a warp to the same map (a pad) on its cell, any other
/// where the game's one rule says (`arrival_cell`: a door's threshold cleared, a directional stairs' own cell).
fn warped(world: &World, from: &str, w: &crate::Warp, elevation: u8) -> At {
    let cell = if w.map == from { w.to } else { crate::arrival_cell(world, &w.map, w.to).0 };
    at_cell(world, w.map.clone(), cell, elevation)
}

/// The player at `cell` of `map`, his elevation as update_elevation leaves it.
fn at_cell(world: &World, map: String, cell: Cell, elevation: u8) -> At {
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

/// The item balls that shut the way to `map` (to `cell` on it, or anywhere on it when None): the balls on a way there that passes the
/// fewest of them, as (map, script) in the order the way meets them, the first the one to take now. A ball is taken by talking to it
/// and is gone after, so a player whose way is shut by one takes it and walks on: FireRed's Hideout B2F has the MOON STONE in the
/// corridor at (2, 5) (RocketHideout_B2F map.json), the one way from the floor's top half to its stairs to B1F's lower half and to
/// the lift's door while B1F's barrier is shut. Empty when no way exists even with every ball taken, or when one exists with none.
///
/// A ball beside the walk that shuts no way to the goal is not named: K08 on 549df225 (BUG-8231613e) took B4F's TM49, nearest of
/// all, on its way to the lift, and K09 (BUG-8967bb0f) walked to B2F's TM12 on its way to Celadon's gym.
pub fn blocking_items(world: &World, from: &At, map: &str, cell: Option<Cell>) -> Vec<(String, String)> {
    let there = |a: &At| a.map == map && cell.map_or(true, |c| c == a.cell);
    if there(from) {
        return Vec::new();
    }
    let shut: Vec<(String, Cell)> = SHUT.with(|s| s.borrow().clone());
    // Dial's search by the number of balls passed: every place is first taken from the lowest count it is reached with, so the
    // way found passes the fewest balls.
    let mut came: HashMap<At, (At, Passed)> = HashMap::new();
    let mut buckets: Vec<VecDeque<(At, usize)>> = vec![VecDeque::from([(from.clone(), 0)])];
    let mut best: HashMap<At, usize> = HashMap::from([(from.clone(), 0)]);
    let mut k = 0;
    while k < buckets.len() {
        while let Some((at, count)) = buckets[k].pop_front() {
            if best.get(&at).is_some_and(|b| *b < count) {
                continue;
            }
            if there(&at) {
                let mut balls: Passed = Vec::new();
                let mut back = at.clone();
                while back != *from {
                    let (prev, passed) = came[&back].clone();
                    balls.splice(0..0, passed);
                    back = prev;
                }
                let mut out: Vec<(String, String)> = Vec::new();
                for (m, c) in balls {
                    if let Some(n) = world.map(&m).npcs.iter().find(|n| n.claims(c) && n.graphics == ITEM_BALL) {
                        let found = (m, n.script.clone());
                        if !out.contains(&found) {
                            out.push(found);
                        }
                    }
                }
                return out;
            }
            if best.len() > LIMIT {
                return Vec::new();
            }
            for d in [NORTH, SOUTH, WEST, EAST] {
                let mut passed: Passed = Vec::new();
                let Some(next) = step_by(world, &at, d, Some(&mut passed)) else { continue };
                if shut.iter().any(|(m, c)| *m == next.map && *c == next.cell) {
                    continue;
                }
                let n = count + passed.len();
                if best.get(&next).is_some_and(|b| *b <= n) {
                    continue;
                }
                best.insert(next.clone(), n);
                came.insert(next.clone(), (at.clone(), passed));
                if buckets.len() <= n {
                    buckets.resize_with(n + 1, VecDeque::new);
                }
                buckets[n].push_back((next, n));
            }
        }
        k += 1;
    }
    Vec::new()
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
    /// P03, BUG-e63c5df0: from the Icefall Cave entrance's water at (17, 21) the sailing way to the back room went north through the waterfall
    /// (x 15 to 19, y 14 to 20), which pushes the surfer back south: 60000 frames between (17, 20) and (17, 21). A sailor takes no waterfall north:
    /// from the water below there is no way to the back room (the way is over the fall, with WATERFALL: Act::Waterfall), and from the pond above (where the
    /// climb ends, 15 to 19, 8 to 13) the way is the ladder at (9, 7), the 1F and its door (3, 6), no waterfall on it.
    #[test]
    fn the_sailing_way_to_the_icefall_back_room_takes_no_waterfall() {
        let w = world();
        let e = "icefall_cave_entrance";
        let at = |c: Cell| At { map: e.into(), cell: c, elevation: w.map(e).elevation(c) };
        assert!(route_surfing(&w, &at(Cell(17, 21)), "icefall_cave_back", None).is_none(), "no way past the fall from the water below it without the climb");
        let pond = at(Cell(17, 12));
        let path = route_surfing(&w, &pond, "icefall_cave_back", None).expect("a way from the pond above the fall to the back room");
        let mut here = pond.clone();
        for d in &path {
            here = step_surfing(&w, &here, *d).expect("each step can be taken");
            assert_ne!(w.map(&here.map).behavior(here.cell), crate::MB_WATERFALL, "the way takes a waterfall at {} {:?}", here.map, here.cell);
        }
        assert_eq!(here.map, "icefall_cave_back");
        // The fall's foot is still a place to sail to (Act::Waterfall climbs it with the HM's prompt), and down the fall is a way (the current's own).
        assert!(route_surfing(&w, &at(Cell(17, 21)), e, Some(Cell(16, 21))).is_some());
        assert!(route_surfing(&w, &pond, e, Some(Cell(17, 21))).is_some(), "down the fall to the water below");
    }
    /// P03, BUG-b598c2a0: Act::Waterfall pressed arrows only from Four Island's quay at (38, 23): the first step onto the water is a jump (face it, press A),
    /// so the walk must know where its way leaves the land. From the quay a way by sea to the entrance exists and its first step is onto water from land.
    #[test]
    fn the_way_by_sea_from_four_island_s_quay_starts_with_a_jump_onto_the_water() {
        let w = world();
        let from = At { map: "four_island".into(), cell: Cell(38, 23), elevation: w.map("four_island").elevation(Cell(38, 23)) };
        let path = route_surfing(&w, &from, "icefall_cave_entrance", None).expect("a way by sea to the entrance");
        let wet = |c: Cell| surfable_behavior(w.map("four_island").behavior(c));
        assert!(!wet(from.cell) && wet(from.cell.offset(path[0])), "the first step leaves the land for the water: {:?}", path[0]);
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
    /// The Rocket Hideout's lift (0.17.0): from B1F's stairs a way leads to the lift with no person in the halls, so no ball shuts it.
    #[test]
    fn the_way_to_the_hideout_s_lift() {
        let w = world();
        let from = At { map: "rocket_hideout_b1f".into(), cell: Cell(17, 2), elevation: 3 };
        assert!(route(&w, &from, LIFT, None).is_some(), "a way from B1F's stairs to the lift");
        assert!(blocking_items(&w, &from, LIFT, None).is_empty(), "no ball to take where a way exists");
    }

    const LIFT: &str = "rocket_hideout_elevator";

    /// The Rocket Hideout as K08 meets it after the LIFT KEY: FireRed's people on its four floors (map.json object_events, all of them
    /// behind flags, which `World::load` leaves out and a Story game places), but for the scripts in `taken`, and both barriers shut by
    /// the floors' own ON_LOAD scripts while their grunts stand unbeaten (RocketHideout_B1F scripts.inc 6-8 and 47-54:
    /// TRAINER_TEAM_ROCKET_GRUNT_12 at (21, 27); RocketHideout_B4F scripts.inc 7-12 and 105-112: the two at the barrier).
    fn hideout_after_the_lift_key(w: &mut World, taken: &[&str]) {
        let raw: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(crate::game_data("world.json")).unwrap()).unwrap();
        for m in raw["maps"].as_array().unwrap().iter().filter(|m| m["id"].as_str().is_some_and(|id| id.starts_with("rocket_hideout_b"))) {
            let id = m["id"].as_str().unwrap();
            let people: Vec<crate::Npc> = m["npcs"].as_array().unwrap().iter().map(|n| serde_json::from_value(n.clone()).unwrap()).collect();
            let map = w.maps.iter_mut().find(|x| x.id == id).unwrap();
            map.npcs = people.into_iter().filter(|n| !taken.iter().any(|t| n.script.ends_with(t))).collect();
            // METATILE_SilphCo_HideoutBarrier_TopLeft_Floor, _TopRight_Floor, _BottomLeft, _BottomRight (metatile_labels.h), impassable.
            let barrier = match id {
                "rocket_hideout_b1f" => Some(Cell(20, 19)),
                "rocket_hideout_b4f" => Some(Cell(17, 12)),
                _ => None,
            };
            if let Some(Cell(x, y)) = barrier {
                for (dx, dy, metatile) in [(0, 0, 0x2ce), (1, 0, 0x2cf), (0, 1, 0x2d6), (1, 1, 0x2d7)] {
                    map.set_metatile(Cell(x + dx, y + dy), metatile, true);
                }
            }
        }
    }

    /// K08 on 549df225 (BUG-8231613e): with the LIFT KEY, from B4F's stairs side the walk found no way to the lift and stood on B3F.
    /// FireRed's way (data/maps/RocketHideout_B2F map.json): up over B3F to B2F, whose top half joins its lower half (the stairs at
    /// (23, 12) to B1F's lower half, the lift's door at (28, 16) and (29, 16)) by one corridor only, the one the MOON STONE's ball stands
    /// in at (2, 5); B1F's own way down to the lift is the barrier at (20, 19), shut while the grunt at (21, 27) stands unbeaten. The
    /// player takes the ball from (2, 4) and walks on. The finder named the nearest ball beside the walk instead, B4F's TM49 at (1, 6),
    /// which shuts nothing; it names the MOON STONE, and with it taken the way exists.
    #[test]
    fn the_way_from_the_lift_key_to_the_lift_takes_b2f_s_moon_stone() {
        let mut w = world();
        hideout_after_the_lift_key(&mut w, &["LiftKey"]);
        let at = |w: &World, map: &str, c: Cell| At { map: map.into(), cell: c, elevation: w.map(map).elevation(c) };
        let moon_stone = ("rocket_hideout_b2f".to_string(), "RocketHideout_B2F_EventScript_ItemMoonStone".to_string());
        // Where the key was taken, beside its ball's cell (3, 2); and B3F's foot of the stairs, where the walk stood.
        for start in [at(&w, "rocket_hideout_b4f", Cell(3, 3)), at(&w, "rocket_hideout_b3f", Cell(15, 19))] {
            assert!(route(&w, &start, LIFT, None).is_none(), "{start:?}: no way with every ball standing");
            assert_eq!(blocking_items(&w, &start, LIFT, None), vec![moon_stone.clone()], "{start:?}: the one ball to take");
        }
        let key = at(&w, "rocket_hideout_b4f", Cell(3, 3));
        // The TM49 is beside the walk (the nearest-first finder named it first, the run's log says) and shuts nothing: with it taken
        // there is still no way.
        assert!(w.map("rocket_hideout_b4f").npcs.iter().any(|n| n.script.ends_with("ItemTM49") && n.at == Cell(1, 6)), "B4F's TM49 at (1, 6)");
        let beside = at(&w, "rocket_hideout_b4f", Cell(2, 6));
        assert!(route(&w, &key, "rocket_hideout_b4f", Some(beside.cell)).is_some(), "the walk reaches (2, 6), beside it");
        assert_eq!(collision(&w, &beside.map, beside.cell, beside.elevation, WEST), Collision::Npc, "the TM49 stands west of (2, 6)");
        let mut without_tm49 = w.clone();
        hideout_after_the_lift_key(&mut without_tm49, &["LiftKey", "ItemTM49"]);
        assert!(route(&without_tm49, &key, LIFT, None).is_none(), "taking the TM49 opens no way");
        // The MOON STONE stands in the corridor, (2, 4) beside it in the walk; taken, a way to the lift exists, over B2F.
        assert!(route(&w, &key, "rocket_hideout_b2f", Some(Cell(2, 4))).is_some(), "the ball is reached from (2, 4)");
        let mut taken = w.clone();
        hideout_after_the_lift_key(&mut taken, &["LiftKey", "ItemMoonStone"]);
        let way = route(&taken, &key, LIFT, None).expect("a way to the lift with the MOON STONE taken");
        let maps = maps_of(&taken, &key, &way);
        assert_eq!(maps.last().map(String::as_str), Some(LIFT));
        assert!(maps.iter().any(|m| m == "rocket_hideout_b2f"), "over B2F: {maps:?}");
        assert!(blocking_items(&taken, &key, LIFT, None).is_empty(), "nothing more to take");
    }

    /// The finder names a ball only when it is on the way: with every ball of the Hideout taken but the MOON STONE and the way to the lift
    /// open (B1F's barrier opened by its grunt's defeat), no ball is named; and the way's balls are named in the order it meets them.
    #[test]
    fn a_ball_off_the_way_is_not_named() {
        let mut w = world();
        hideout_after_the_lift_key(&mut w, &["LiftKey"]);
        let b1f = w.maps.iter_mut().find(|m| m.id == "rocket_hideout_b1f").unwrap();
        // RocketHideout_B1F_EventScript_RemoveBarrier (scripts.inc 56-62): METATILE_SilphCo_HideoutFloor_ShadeFull and _HideoutFloor, open.
        for (c, metatile) in [(Cell(20, 19), 0x282), (Cell(21, 19), 0x281), (Cell(20, 20), 0x282), (Cell(21, 20), 0x281)] {
            b1f.set_metatile(c, metatile, false);
        }
        let key = At { map: "rocket_hideout_b4f".into(), cell: Cell(3, 3), elevation: 3 };
        assert!(route(&w, &key, LIFT, None).is_some(), "B1F's corridor leads down to the lift once its barrier is open");
        assert!(blocking_items(&w, &key, LIFT, None).is_empty(), "no ball shuts a way that is open");
        assert!(blocking_items(&w, &key, "nowhere_at_all", None).is_empty(), "no ball for a place no way reaches");
    }
    /// The Icefall Cave's ice (BUG-1ce5b11d, ForcedMovement_Slip): a step onto ice ends where the slide does, so the planner finds the way over B1F's sliding ice to the ladder (15, 16)
    /// that leads up to 1F's HM07 ball at (12, 16), and every step of it is one the game's own step takes (Game::spin_step slips on ice).
    #[test]
    fn the_icefall_cave_s_sliding_ice_is_planned_to_the_ladder_and_the_ball() {
        let w = World::load(&crate::game_data("world.json")).expect("world.json");
        let at = |map: &str, c: Cell| At { map: map.into(), cell: c, elevation: w.map(map).elevation(c) };
        // B1F: from (16, 9), where 1F's thin ice at (16, 9) drops him (warphole keeps his x and y: FourIsland_IcefallCave_1F FallDownHole), to the ladder (15, 16): the way crosses the ice (x 14 to 19), which a plain walk could not step over.
        let start = at("icefall_cave_b1f", Cell(16, 9));
        let way = route(&w, &start, "icefall_cave_b1f", Some(Cell(15, 16))).expect("a way over B1F's ice to the ladder (15, 16)");
        let mut here = start.clone();
        let (mut on_ice, mut slid) = (false, false);
        for d in &way {
            let next = step(&w, &here, *d).expect("every step of the way is one the game takes");
            slid |= (next.cell.0 - here.cell.0).abs() + (next.cell.1 - here.cell.1).abs() > 1;
            on_ice |= crate::is_slippery(w.map(&next.map).behavior(next.cell));
            here = next;
        }
        assert!(on_ice && slid, "the way goes over the ice and a step on it slides more than one cell");
        // Every ice step the planner takes ends where the game's own step does (a Game on the same cell, the same key, ticked until the ice lets him go).
        let mut g = crate::Game::new(&w, "icefall_cave_b1f");
        g.position = Cell(16, 9);
        g.update_elevation(&w);
        let mut here = start.clone();
        for d in &way {
            let next = step(&w, &here, *d).unwrap();
            if next.map != "icefall_cave_b1f" {
                break;
            }
            g.facing = *d;
            g.continuous = true;
            g.tick(&w, crate::Input { direction: Some(*d), run: false, interact: false });
            for _ in 0..4000 {
                if g.motion.is_none() && !g.spinning() && !g.slipping() {
                    break;
                }
                g.tick(&w, crate::Input::default());
            }
            assert_eq!(g.position, next.cell, "the game's step from {:?} {d:?} ends where the planner says", here.cell);
            here = next;
        }
        // 1F: from the ladder's cell to a cell beside the HM07 ball (12, 16).
        let up = at("icefall_cave_1f", Cell(15, 16));
        assert!([Cell(11, 16), Cell(13, 16), Cell(12, 15), Cell(12, 17)].iter().any(|c| route(&w, &up, "icefall_cave_1f", Some(*c)).is_some()), "a way from the ladder to a cell beside the ball");
    }

    /// P04 (the Dotted Hole, Six Island): the Sapphire Room is reached down the hole at 1F (6, 5) and then through the braille's exits, B1F's top (6, 1), B2F's left (1, 5), B3F's right
    /// (11, 5) and B4F's bottom (6, 9); every other exit leads back to 1F (SixIsland_DottedHole_1F scripts.inc, the BrailleUp, Left, Right and Down signs). The walk finds that
    /// way from the data: the hole is a step (a MB_FALL_WARP tile drops him), the room's door on 1F (13, 5) is behind ledges and is no way in.
    #[test]
    fn the_dotted_hole_is_walked_down_the_braille_s_exits_to_the_sapphire_room() {
        let w = World::load(&crate::game_data("world.json")).expect("world.json");
        let start = At { map: "dotted_hole_1f".into(), cell: Cell(6, 8), elevation: w.map("dotted_hole_1f").elevation(Cell(6, 8)) };
        let way = route(&w, &start, "dotted_hole_sapphire_room", None).expect("a way from the Dotted Hole's 1F to the Sapphire Room");
        let mut here = start.clone();
        let mut maps = vec![here.map.clone()];
        for d in &way {
            here = step(&w, &here, *d).expect("every step is one the game takes");
            if maps.last() != Some(&here.map) {
                maps.push(here.map.clone());
            }
        }
        assert_eq!(maps, ["dotted_hole_1f", "dotted_hole_b1f", "dotted_hole_b2f", "dotted_hole_b3f", "dotted_hole_b4f", "dotted_hole_sapphire_room"], "the way goes down the maze by the braille's exits, not through 1F's side door");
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

    /// K19.1 (BUG-99b173c0): from the water at (10, 95) on Route 23 the way to Victory Road climbed out onto (10, 94), where the MARSHBADGE
    /// guard stands; FireRed keeps a surfer on the water there (CanStopSurfing). The way by sea goes on over the water at x 7 to 9 instead.
    #[test]
    fn a_surfer_does_not_climb_out_onto_route_23_s_guard() {
        let w = world();
        let at = At { map: "route23".into(), cell: Cell(10, 95), elevation: 1 };
        assert!(w.map("route23").npcs.iter().any(|n| n.claims(Cell(10, 94))), "the MARSHBADGE guard stands at (10, 94)");
        assert!(step_surfing(&w, &at, NORTH).is_none(), "no landing on the guard");
        let way = route_surfing(&w, &at, "victory_road_1f", None).expect("a way by sea to Victory Road");
        let mut here = at.clone();
        for d in &way {
            here = step_surfing(&w, &here, *d).expect("each step can be taken");
            assert!(!(here.map == "route23" && here.cell == Cell(10, 94)), "the way crosses the guard's cell");
        }
        assert_eq!(here.map, "victory_road_1f");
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

    /// K16 (story_smoke_volcano.rs) starts where K15 ends, by ZAPDOS in the Power Plant (5, 10): its doors lead out to Route 10's far bank
    /// (pokefirered data/maps/PowerPlant/map.json, warps to MAP_ROUTE10), so a walk finds no way to Saffron's Center (BUG-07c6b16b stood
    /// there); a way by sea leads to Route 10's Center, and from its door a walk reaches Saffron's Center.
    #[test]
    fn the_power_plant_is_left_by_sea_to_route_10_s_center() {
        let w = world();
        let start = At { map: "power_plant".into(), cell: Cell(5, 10), elevation: w.map("power_plant").elevation(Cell(5, 10)) };
        assert!(route(&w, &start, "saffron_center", None).is_none(), "no walk leaves the plant's bank");
        let by_sea = route_surfing(&w, &start, "route10_center", None).expect("a way over Route 10's water to its Center");
        assert!(!by_sea.is_empty());
        let door = w.map("route10").warps.iter().find(|x| x.map == "route10_center").expect("Route 10's Center door").at;
        let center = At { map: "route10".into(), cell: door, elevation: w.map("route10").elevation(door) };
        assert!(route(&w, &center, "saffron_center", None).is_some(), "from Route 10's Center a walk reaches Saffron's Center");
    }

    /// K16.8 (BUG-3587b8d3): the beat "Cinnabar Island by sea" is reached on the island's water, at (23, 10), height 1, still surfing; a walk
    /// from there finds no way to the Center (route() has no water), and a way by sea does (Act::Sail lands on the island and goes in).
    #[test]
    fn cinnabar_s_center_is_reached_from_its_water_by_sea_and_not_on_foot() {
        let w = world();
        let start = At { map: "cinnabar_island".into(), cell: Cell(23, 10), elevation: 1 };
        assert!(route(&w, &start, "cinnabar_center", None).is_none(), "no walk from the water");
        let by_sea = route_surfing(&w, &start, "cinnabar_center", None).expect("a way by sea onto the island and into the Center");
        assert!(!by_sea.is_empty());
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
        // The back room lies over the entrance's waterfall (BUG-e63c5df0): from the harbor SURF alone finds no way; the leg climbs it first (Act::Waterfall).
        assert!(route_surfing(&w, &harbor, "icefall_cave_back", None).is_none(), "no way with SURF alone from the harbor's door to the back room");
        assert!(route_surfing(&w, &harbor, "icefall_cave_entrance", None).is_some_and(|p| !p.is_empty()), "a way with SURF from the harbor's door to the cave's entrance");
    }

    /// P02 (story_smoke_rainbow.rs): Kindle Road joins One Island and Mt. Ember by water. From CELIO's Pokemon Center (15, 7), where P02.2 stood on
    /// fdb9bac (BUG-af16cc7a, "no way from one_island_center to mt_ember_exterior"), a walk finds no way; with SURF there is one, and one back.
    #[test]
    fn one_island_and_mt_ember_are_joined_by_water_and_not_on_foot() {
        let w = world();
        let center = At { map: "one_island_center".into(), cell: Cell(15, 7), elevation: w.map("one_island_center").elevation(Cell(15, 7)) };
        assert!(route(&w, &center, "mt_ember_exterior", None).is_none(), "no way on foot from the Pokemon Center to Mt. Ember");
        assert!(route_surfing(&w, &center, "mt_ember_exterior", None).is_some_and(|p| !p.is_empty()), "a way with SURF from the Pokemon Center to Mt. Ember");
        let sp = w.map("mt_ember_exterior").spawn;
        let ember = At { map: "mt_ember_exterior".into(), cell: sp, elevation: w.map("mt_ember_exterior").elevation(sp) };
        assert!(route_surfing(&w, &ember, "one_island_center", None).is_some_and(|p| !p.is_empty()), "a way with SURF from Mt. Ember back to the Pokemon Center");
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

    /// BUG-9267638e census, over every map: every cell a warp puts the player on has at least one way off that is not a warp straight
    /// back to the map he came from.
    ///
    /// - The warps counted are FireRed's own (a `LANE` leads where its neighbour does), and only the ones a step takes: the warp fires
    ///   (`Map::fires`), and a step from a cell beside it lands on the warp's map. FireRed also has warp events that no step reaches,
    ///   such as the third cell of the Safari Zone's North-East arrow pair, which is a wall.
    /// - The landing is the game's (`arrival_cell`; a pad's own cell, as `Game::arrive` does).
    /// - A way off is a step the game takes from the landing (`step`: walls, ledges, elevations, the people the world places). It
    ///   counts when it lands on floor, across a map's edge, or on a warp to anywhere but the map he left.
    ///
    /// On 549df225 three landings failed this, each boxed in by stairs lanes back where the player came from:
    /// - the S.S. Anne 2F corridor's (30, 2), from the captain's office;
    /// - Pokemon Tower 2F (4, 10), from 3F;
    /// - Pokemon Tower 5F (18, 10), from 6F.
    ///
    /// `rooms::keeps_arrival_way_off` is the fix. The landings named in `KNOWN` have no step off in the data. FireRed itself moves the player off them, and each is checked to
    /// still be such a landing, so the list cannot go stale. Any other landing with no way off fails the census.
    #[test]
    fn every_warp_arrival_has_a_way_off_that_is_no_warp_straight_back() {
        /// The landings FireRed moves the player off by its own script or layout, as (map, cell, why).
        const KNOWN: [(&str, (i32, i32), &str); 2] = [
            // The Elite Four's doorway is shipped blocked. LORELEI's room's OnFrame script walks the player in from it
            // (pokemon_league.inc 10-17, PokemonLeague_EventScript_EnterRoom: Common_Movement_WalkUp5). The rooms after hers are
            // entered through doors that FireRed ships shut and a script opens (PokemonLeague_EventScript_SetDoorOpen), so no
            // step of the census takes them.
            ("league_lorelei", (6, 12), "the League's EnterRoom walk"),
            // FireRed's tunnel east end is rock in the first layout. It is the dug-out layout's floor, which ON_TRANSITION sets once the
            // National Pokedex is on (ThreeIsland_DunsparceTunnel scripts.inc 5-14). The port's cave mouth it is entered from, (38, 5),
            // stands in a pocket of the port that no walk reaches but the dug-out tunnel (checked below).
            ("three_island_dunsparce_tunnel", (25, 5), "the dug-out tunnel's floor"),
        ];
        let w = world();
        let dirs = [NORTH, SOUTH, WEST, EAST];
        let mut landings: std::collections::BTreeSet<(String, (i32, i32), u8, String)> = Default::default();
        let mut untaken = 0;
        for from in &w.maps {
            for warp in from.warps.iter().filter(|x| x.source_index != crate::LANE && from.fires(x) && w.maps.iter().any(|d| d.id == x.map)) {
                let taken = dirs.iter().any(|d| {
                    let beside = Cell(warp.at.0 - d.0, warp.at.1 - d.1);
                    from.terrain_walkable(beside) && step(&w, &At { map: from.id.clone(), cell: beside, elevation: from.elevation(beside) }, *d).is_some_and(|a| a.map == warp.map)
                }) || from.warp_way(warp).is_some_and(|d| {
                    // A directional stairs is taken from on it too, its own way (TryArrowWarp, BUG-d65a974e).
                    step(&w, &At { map: from.id.clone(), cell: warp.at, elevation: from.elevation(warp.at) }, d).is_some_and(|a| a.map == warp.map)
                });
                if !taken {
                    untaken += 1;
                    continue;
                }
                let cell = if warp.map == from.id { warp.to } else { crate::arrival_cell(&w, &warp.map, warp.to).0 };
                let e = w.map(&warp.map).elevation(cell);
                let elevation = if e != 0 && e != 15 { e } else { from.elevation(warp.at) };
                landings.insert((warp.map.clone(), (cell.0, cell.1), elevation, from.id.clone()));
            }
        }
        let (mut faults, mut known): (Vec<String>, Vec<&str>) = (Vec::new(), Vec::new());
        for (map, (x, y), elevation, from) in &landings {
            let (m, cell) = (w.map(map), Cell(*x, *y));
            let at = At { map: map.clone(), cell, elevation: *elevation };
            // A way off is a step that does not go straight back (a directional stairs' own way from its landing is the warp back, BUG-d65a974e;
            // a step onto an exit mat any other way than its arrow's is a step onto floor, BUG-04b7f29b).
            let off = dirs.iter().any(|d| step(&w, &at, *d).is_some_and(|a| a.map != *from || map == from) && !m.warp_taken_by(cell.offset(*d), *d).is_some_and(|back| back.map == *from));
            if off {
                continue;
            }
            match KNOWN.iter().find(|k| k.0 == map && k.1 == (*x, *y)) {
                Some(k) => known.push(k.0),
                None => {
                    let steps: Vec<String> = dirs.iter().map(|d| format!("{d:?} {:?}", step(&w, &at, *d).map(|a| (a.map, a.cell)))).collect();
                    faults.push(format!("{map} {cell:?} (from {from}): {}", steps.join(", ")));
                }
            }
        }
        println!("{} warp landings ({untaken} warps no step takes left out), {} known, {} with no way off but a warp straight back", landings.len(), known.len(), faults.len());
        assert!(landings.len() > 900, "{} landings", landings.len());
        assert!(faults.is_empty(), "{} landings with no way off: {faults:#?}", faults.len());
        for k in KNOWN {
            assert!(known.contains(&k.0), "{} {:?} ({}) has a way off now: take it out of KNOWN", k.0, k.1, k.2);
        }
        // The Dunsparce Tunnel's east end: in the first layout no walk from the port's harbour reaches the cell before the cave mouth.
        let port = w.map("three_isle_port");
        let harbour = port.warps.iter().find(|x| x.map == "three_island_harbor").expect("the port's harbour door").at;
        let at = At { map: port.id.clone(), cell: harbour, elevation: port.elevation(harbour) };
        assert!(route(&w, &at, "three_isle_port", Some(Cell(38, 6))).is_none(), "the port's east pocket is reached on foot");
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
    /// P10, round 111: from Cerulean Cave 1F's plateau (height 4) at (29, 8) the water at (29, 7) is no jump (the game asks for the land's height 3), so no way by sea starts with a step north there.
    #[test]
    fn no_jump_onto_the_water_from_the_cave_plateau_at_a_height_other_than_the_land() {
        let w = world();
        let m = w.map("cerulean_cave_1f");
        let from = At { map: "cerulean_cave_1f".into(), cell: Cell(29, 8), elevation: m.elevation(Cell(29, 8)) };
        assert_ne!(from.elevation, crate::surf::LAND, "the plateau is not at the land's height");
        assert!(step_surfing(&w, &from, Cell(0, -1)).is_none(), "no jump from the plateau");
    }

    type Came = HashMap<String, Option<(String, Cell, Cell)>>;

    /// Every map walked to from `starts`, each with where it was first entered from; and the maps in that order.
    fn walked(world: &World, starts: Vec<At>, surf: bool) -> (Came, Vec<String>) {
        let (mut came, mut order) = (Came::new(), Vec::new());
        let mut seen: std::collections::HashSet<At> = Default::default();
        let mut queue = VecDeque::new();
        for at in starts {
            if came.insert(at.map.clone(), None).is_none() {
                order.push(at.map.clone());
            }
            if seen.insert(at.clone()) {
                queue.push_back(at);
            }
        }
        while let Some(at) = queue.pop_front() {
            for d in [NORTH, SOUTH, WEST, EAST] {
                let next = if surf { step_surfing(world, &at, d) } else { step(world, &at, d) };
                let Some(next) = next else { continue };
                if !seen.insert(next.clone()) {
                    continue;
                }
                if !came.contains_key(&next.map) {
                    came.insert(next.map.clone(), Some((at.map.clone(), at.cell, next.cell)));
                    order.push(next.map.clone());
                }
                queue.push_back(next);
            }
        }
        (came, order)
    }

    /// The path check (a tool): each place FireRed's own world is walked to is walked to on the made world with the same HMs, people
    /// gone and the layers' gates open. It prints the first places where the two part.
    #[test]
    fn made_world_reaches_what_firered_s_does() {
        let Some(folder) = crate::world_zone::setting(std::env::var_os(crate::world_zone::SETTING)) else { return };
        let path = crate::game_data("world.json");
        let (tree, boulder, rock) = ("OBJ_EVENT_GFX_CUT_TREE", "OBJ_EVENT_GFX_PUSHABLE_BOULDER", "OBJ_EVENT_GFX_ROCK_SMASH_ROCK");
        let read = crate::world_zone::read(&folder).unwrap();
        let stages: [(&str, Vec<&str>, bool); 4] = [("no HM", vec![], false), ("CUT", vec![tree], false), ("CUT SURF STRENGTH", vec![tree, boulder], true), ("every HM", vec![tree, boulder, rock], true)];
        for (name, cleared, surf) in stages {
            let keep = |_: &str, n: &crate::Npc| [tree, boulder, rock].contains(&n.graphics.as_str()) && !cleared.contains(&n.graphics.as_str());
            let base = crate::world_zone::places(None, &path, &keep).unwrap();
            let mut made = crate::world_zone::places(Some(&folder), &path, &keep).unwrap();
            let laid = made.laid.clone().expect("a made world with layers");
            for (place, cell) in laid.gate_cells() {
                if let Some(m) = made.maps.iter_mut().find(|m| m.id == place) {
                    m.set_metatile(cell, 1, false);
                }
            }
            let (zone, bed) = read.start.clone();
            let room = laid.place_of(&zone).to_owned();
            let starts = |world: &World, bed: Cell| {
                let mut starts = vec![at_cell(world, room.clone(), bed, 3)];
                for m in world.maps.iter().filter(|m| m.id.ends_with("_island_harbor") || m.id == "safari_zone_center") {
                    for w in &m.warps {
                        for d in [NORTH, SOUTH, WEST, EAST] {
                            let c = w.at.offset(d);
                            if m.terrain_walkable(c) && m.holds(c) {
                                starts.push(at_cell(world, m.id.clone(), c, 3));
                            }
                        }
                    }
                }
                starts
            };
            let (theirs, order) = walked(&base, starts(&base, Cell(6, 6)), surf);
            let (ours, _) = walked(&made, starts(&made, bed), surf);
            let missing: Vec<&String> = order.iter().filter(|m| !ours.contains_key(*m)).collect();
            eprintln!("PATH [{name}] FireRed walks {} places, the made world {}; {} missing", theirs.len(), ours.len(), missing.len());
            for m in &missing {
                if let Some((from, at, to)) = &theirs[m.as_str()] {
                    if ours.contains_key(from) {
                        eprintln!("PATH [{name}] BREAK {from} {at:?} (made cell {:?}) -> {m} {to:?} (made cell {:?})", made.zone_cell(from, *at), made.zone_cell(m, *to));
                    }
                }
            }
            eprintln!("PATH [{name}] missing: {}", missing.iter().map(|m| m.as_str()).collect::<Vec<_>>().join(" "));
        }
        let none: Vec<String> = Vec::new();
        eprintln!("PATH done {}", none.len());
    }
}

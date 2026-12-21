//! After the credits: the ways to the places the story games end on are walked through the program's own step (`Game::tick`: collisions, elevation, warps) on FireRed's
//! own data, as Icefall's ice is (puzzle_tests.rs): Seafoam Islands B4F to ARTICUNO, Navel Rock from the harbour to Ho-Oh and Lugia and back, Birth Island's harbour to
//! the triangle's end. The Trainer Tower from its door to the roof is walked, trainer by trainer, in field_screen/tower_floor_tests.rs. A way that does not go
//! through is a fault of the program or of the data, not of the test.

use super::*;
use std::collections::{HashMap, VecDeque};

fn world() -> World {
    World::load(&game_data("world.json")).unwrap()
}

fn at(world: &World, map: &str, cell: Cell) -> Game {
    let mut g = Game::new(world, map);
    g.position = cell;
    g.elevation = world.map(map).elevation(cell);
    g.previous = (map.into(), cell);
    g
}

/// One key press, settled: the step the game takes, and until his motion is over.
fn press(world: &World, game: &Game, d: Cell) -> Game {
    let mut g = game.clone();
    g.facing = d;
    g.continuous = true;
    g.tick(world, Input { direction: Some(d), run: false, interact: false });
    let mut ticks = 0;
    while g.motion.is_some() || g.spin.is_some() || g.slip {
        g.tick(world, Input { direction: Some(d), run: false, interact: false });
        ticks += 1;
        assert!(ticks < 4000, "he never settles at {:?} {:?}", game.map, game.position);
    }
    g
}

/// Breadth first over (map, cell) by key presses through the game's own step, warps included; `None` when no way reaches `goal`.
fn walk(world: &World, from: Game, goal: &dyn Fn(&Game) -> bool) -> Option<(Game, Vec<String>)> {
    let mut seen: HashMap<(String, i32, i32), (Option<(String, i32, i32)>, &'static str)> = HashMap::new();
    let key = |g: &Game| (g.map.clone(), g.position.0, g.position.1);
    let mut queue = VecDeque::new();
    seen.insert(key(&from), (None, ""));
    queue.push_back(from);
    while let Some(g) = queue.pop_front() {
        if goal(&g) {
            let mut maps = vec![g.map.clone()];
            let mut k = key(&g);
            while let Some((Some(prev), _)) = seen.get(&k) {
                if maps.last() != Some(&prev.0) {
                    maps.push(prev.0.clone());
                }
                k = prev.clone();
            }
            maps.reverse();
            return Some((g, maps));
        }
        assert!(seen.len() < 300_000, "the search is out of hand");
        for (d, name) in [(NORTH, "north"), (SOUTH, "south"), (EAST, "east"), (WEST, "west")] {
            let next = press(world, &g, d);
            let k = key(&next);
            if !seen.contains_key(&k) {
                seen.insert(k.clone(), (Some(key(&g)), name));
                queue.push_back(next);
            }
        }
    }
    let mut by: std::collections::BTreeMap<&str, usize> = std::collections::BTreeMap::new();
    for k in seen.keys() {
        *by.entry(k.0.as_str()).or_default() += 1;
    }
    eprintln!("the search ended with {} states: {by:?}", seen.len());
    None
}

fn beside(g: &Game, map: &str, target: Cell) -> bool {
    g.map == map && (g.position.0 - target.0).abs() + (g.position.1 - target.1).abs() == 1
}

/// Seafoam Islands B4F (data/maps/SeafoamIslands_B4F): from each of the ways in from B3F the land leads to a cell beside ARTICUNO at (9, 2), through the floor's
/// own collision; the two boulders at (8, 18) and (9, 18) stand in front of the south ladders, so those are reached from the floor's middle, not the other way.
#[test]
fn seafoam_b4f_leads_to_articuno_from_its_ways_in() {
    let world = world();
    let articuno = Cell(9, 2);
    eprintln!("b4f npcs: {:?}", world.map("seafoam_islands_b4f").npcs.iter().map(|n| (n.at, n.name.clone())).collect::<Vec<_>>());
    for start in [Cell(15, 10), Cell(14, 9)] {
        let from = at(&world, "seafoam_islands_b4f", start);
        let (_, maps) = walk(&world, from, &|g| beside(g, "seafoam_islands_b4f", articuno)).unwrap_or_else(|| panic!("no way on foot from {start:?} to a cell beside ARTICUNO"));
        eprintln!("articuno from {start:?}: {maps:?}");
    }
}

/// Navel Rock (data/maps/NavelRock_*): from the harbour the island's climb goes to HO-OH on the summit and back, and the fork's other way down to LUGIA at the base and back.
#[test]
fn navel_rock_leads_from_the_harbour_to_both_birds_and_back() {
    let world = world();
    let start = at(&world, "navel_rock_harbor", world.map("navel_rock_harbor").spawn);
    let (ho_oh, lugia) = (Cell(9, 6), Cell(10, 15));
    let (at_ho_oh, maps) = walk(&world, start.clone(), &|g| beside(g, "navel_rock_summit", ho_oh)).unwrap_or_else(|| panic!("no way from the harbour to a cell beside HO-OH"));
    eprintln!("ho-oh: {maps:?}");
    let (_, back) = walk(&world, at_ho_oh, &|g| g.map == "navel_rock_harbor").unwrap_or_else(|| panic!("no way from HO-OH back to the harbour"));
    eprintln!("ho-oh back: {back:?}");
    let (at_lugia, maps) = walk(&world, start, &|g| beside(g, "navel_rock_base", lugia)).unwrap_or_else(|| panic!("no way from the harbour to a cell beside LUGIA"));
    eprintln!("lugia: {maps:?}");
    let (_, back) = walk(&world, at_lugia, &|g| g.map == "navel_rock_harbor").unwrap_or_else(|| panic!("no way from LUGIA back to the harbour"));
    eprintln!("lugia back: {back:?}");
}

/// Birth Island (data/maps/BirthIsland_*): from the harbour a way goes to the cell beside the triangle's end (DEOXYS at (15, 3)), past the meteorite at (15, 12).
#[test]
fn birth_island_leads_from_the_harbour_to_the_triangles_end() {
    let world = world();
    let start = at(&world, "birth_island_harbor", world.map("birth_island_harbor").spawn);
    let (_, maps) = walk(&world, start, &|g| beside(g, "birth_island_exterior", Cell(15, 3))).unwrap_or_else(|| panic!("no way from the harbour to a cell beside DEOXYS"));
    eprintln!("birth island: {maps:?}");
}

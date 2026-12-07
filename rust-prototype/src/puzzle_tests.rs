//! 0.18.2 puzzle-solving-tests: every puzzle's solving run, as rules on the field state with no window (the maps from the data, steps applied to
//! a `Game`). The expected cells and targets are the decomp's: its rules (cited at each test) or its map files (decomp_warps.rs).
//! The script-driven puzzles (cans, doors, switches, boulders) are in field_screen/puzzle_tests.rs, through FireRed's own scripts.
mod decomp_warps;

use super::*;

fn world() -> World {
    World::load(&game_data("world.json")).unwrap()
}

/// The id of the map the decomp calls `source` (data/maps/<source>).
fn id_of(world: &World, source: &str) -> String {
    world.maps.iter().find(|m| m.source == source).unwrap_or_else(|| panic!("no map from {source}")).id.clone()
}

/// Where the spinner floor carries the player who steps onto the arrow `arrow`, by FireRed's rule (field_player_avatar.c 201-221
/// TryUpdatePlayerSpinDirection, 255-275 TryDoMetatileBehaviorForcedMovement, 292-319 DoForcedMovement, 355-375 ForcedMovement_SpinRight..Down):
/// he goes the way the arrow points; on each tile he reaches a stopping tile (MB_STOP_SPINNING) holds him, another arrow turns him, plain
/// floor leaves the way as it was; a wall (a collision) ends it where he stands.
fn fireds_stop(map: &Map, arrow: Cell) -> Cell {
    let mut way = spin_direction(map.behavior(arrow)).expect("an arrow");
    let mut at = arrow;
    for _ in 0..10_000 {
        let next = at.offset(way);
        if !map.terrain_walkable(next) {
            return at;
        }
        at = next;
        let b = map.behavior(at);
        if b == MB_STOP_SPINNING {
            return at;
        }
        if let Some(d) = spin_direction(b) {
            way = d;
        }
    }
    panic!("the spinner floor never lets him go from {arrow:?}");
}

/// One key press, settled: the step, and every step the spinner floor adds, until he is his own again.
fn press(world: &World, game: &Game, d: Cell) -> Game {
    let mut g = game.clone();
    g.facing = d;
    g.continuous = true;
    g.tick(world, Input { direction: Some(d), run: false, interact: false });
    let mut ticks = 0;
    while g.motion.is_some() || g.spin.is_some() {
        g.tick(world, Input::default());
        ticks += 1;
        assert!(ticks < 4000, "the spinner floor never lets him go from {:?} {:?}", game.map, game.position);
    }
    g
}

/// Every arrow of a spinner floor, stepped on from a plain neighbour, carries the player to the cell FireRed's rule stops him on.
fn every_arrow_ends_on_its_stop_cell(map_id: &str, arrows: usize, stops: usize) {
    let world = world();
    let map = world.map(map_id);
    let arrow_cells: Vec<Cell> = (0..map.height() as i32).flat_map(|y| (0..map.width() as i32).map(move |x| Cell(x, y))).filter(|c| spin_direction(map.behavior(*c)).is_some()).collect();
    let stop_cells = (0..map.height() as i32).flat_map(|y| (0..map.width() as i32).map(move |x| Cell(x, y))).filter(|c| map.behavior(*c) == MB_STOP_SPINNING).count();
    assert_eq!((arrow_cells.len(), stop_cells), (arrows, stops), "{map_id}: the tiles of the floor");
    let mut tried = 0;
    for arrow in arrow_cells {
        // A plain walkable neighbour to step from: the key goes towards the arrow.
        let from = [NORTH, SOUTH, EAST, WEST].into_iter().map(|d| (arrow.offset(d), Cell(-d.0, -d.1))).find(|(c, _)| map.terrain_walkable(*c) && spin_direction(map.behavior(*c)).is_none() && map.behavior(*c) != MB_STOP_SPINNING);
        let Some((from, key)) = from else { continue };
        let mut g = Game::new(&world, map_id);
        g.position = from;
        g.elevation = map.elevation(from);
        let g = press(&world, &g, key);
        assert_eq!(g.map, map_id);
        assert_eq!(g.position, fireds_stop(map, arrow), "{map_id}: the arrow at {arrow:?} stepped on from {from:?}");
        assert!(!g.spinning());
        tried += 1;
    }
    assert!(tried * 4 >= arrows * 3, "{map_id}: most arrows could be stepped on from plain floor ({tried} of {arrows})");
}

/// The Viridian Gym's spinner floor (data/maps/ViridianCity_Gym, metatile behaviours MB_SPIN_*): every arrow ends on its stop cell.
#[test]
fn every_arrow_of_the_viridian_gym_ends_on_its_stop_cell() {
    every_arrow_ends_on_its_stop_cell("viridian_gym", 12, 12);
}

/// The Rocket Hideout's B2F and B3F (data/maps/RocketHideout_B2F, _B3F): every arrow ends on its stop cell.
#[test]
fn every_arrow_of_the_rocket_hideout_ends_on_its_stop_cell() {
    every_arrow_ends_on_its_stop_cell("rocket_hideout_b2f", 42, 12);
    every_arrow_ends_on_its_stop_cell("rocket_hideout_b3f", 16, 6);
}

/// The pads of the Saffron Gym and Silph Co., the rooms of the Lost Cave, the falls of the Dotted Hole and the Icefall, the stairs and holes of the
/// Seafoam, Victory Road, Mt. Ember, Ruin Valley, Sevault Canyon, the Mansion and the Hideout, and the gyms': every warp of each map is where the decomp's
/// map.json puts it and, walked onto, takes the player where the warp its dest_warp_id names stands (a pad, a hole or a stairway; a door leaves him a cell off
/// it, as `arrival_cell` says), and a hole (MB_FALL_WARP) is a fall.
#[test]
fn every_warp_of_the_puzzle_maps_takes_him_where_the_decomp_says() {
    let world = world();
    let (mut walked, mut pads, mut falls) = (0, 0, 0);
    for (source, rows) in decomp_warps::WARPS {
        let id = id_of(&world, source);
        let map = world.map(&id);
        // The game adds warps the decomp has not, and marks them LANE: the cells of a doorway or a stairway's landing beside a warp (doors.rs, rooms.rs); each
        // goes where a warp of the decomp does. Every other warp is the decomp's.
        for w in &map.warps {
            let own = rows.iter().any(|r| Cell(r.0, r.1) == w.at);
            let lane = w.source_index == LANE && rows.iter().any(|r| id_of(&world, r.2) == w.map && Cell(r.3, r.4) == w.to);
            assert!(own || lane, "{source}: a warp at {:?} to {} {:?} the decomp does not have", w.at, w.map, w.to);
        }
        for &(x, y, dest, dx, dy) in *rows {
            let w = map.warps.iter().find(|w| w.at == Cell(x, y)).unwrap_or_else(|| panic!("{source}: no warp at {x},{y}"));
            let dest_id = id_of(&world, dest);
            assert_eq!((w.map.as_str(), w.to), (dest_id.as_str(), Cell(dx, dy)), "{source}: the warp at {x},{y}");
            let mut g = Game::new(&world, &id);
            g.position = Cell(x, y);
            g.arrive(&world);
            let (cell, _) = arrival_cell(&world, &dest_id, Cell(dx, dy));
            assert_eq!((g.map.as_str(), g.position), (dest_id.as_str(), if dest_id == id { Cell(dx, dy) } else { cell }), "{source}: the warp at {x},{y}");
            assert_eq!(g.fell, map.behavior(Cell(x, y)) == MB_FALL_WARP, "{source}: a hole is a fall, {x},{y}");
            walked += 1;
            pads += usize::from(dest_id == id);
            falls += usize::from(map.behavior(Cell(x, y)) == MB_FALL_WARP);
        }
    }
    assert!(walked >= 300 && pads >= 37 && falls >= 31, "the warps were walked: {walked}, {pads} pads, {falls} falls");
}

//! BL-3279: FireRed's water needs SURF (water metatiles stand at elevation 1, the walking player at 3: field_player_avatar.c
//! and event_object_movement.c IsElevationMismatchAt turn him back), and this game has no surfing: so wherever a player can
//! come into a map (its first cell, a warp's landing, across a connection), the cells he can walk to by the game's own
//! collision rule are never water. One walk over every map; any water cell reached is named with the way there.
use firered_native_prototype::{collision, Cell, Collision, World, EAST, NORTH, SOUTH, WEST};
use std::collections::{HashSet, VecDeque};

/// The elevation FireRed gives a player who stands on `cell`: the tile's own, 3 on a tile that keeps the one he had
/// (height 0 or 15).
fn elevation_on(world: &World, map: &str, cell: Cell, had: u8) -> u8 {
    let e = world.map(map).elevation(cell);
    if e != 0 && e != 15 { e } else { had }
}

#[test]
fn no_walk_over_any_map_reaches_a_water_cell() {
    let world = World::load(std::path::Path::new("data/world.json")).unwrap();
    // Where a player can first stand on each map: its spawn, every warp's landing, and every walkable cell on an edge
    // that joins another map (he comes across it).
    let mut seeds: Vec<(String, Cell)> = Vec::new();
    for m in &world.maps {
        seeds.push((m.id.clone(), m.spawn));
        for w in &m.warps {
            seeds.push((w.map.clone(), w.to));
        }
        for c in &m.connections {
            let (w, h) = (m.width() as i32, m.height() as i32);
            let edge: Vec<Cell> = match c.direction.as_str() {
                "up" => (0..w).map(|x| Cell(x, 0)).collect(),
                "down" => (0..w).map(|x| Cell(x, h - 1)).collect(),
                "left" => (0..h).map(|y| Cell(0, y)).collect(),
                _ => (0..h).map(|y| Cell(w - 1, y)).collect(),
            };
            seeds.extend(edge.into_iter().map(|e| (m.id.clone(), e)));
        }
    }
    let mut seen: HashSet<(String, Cell, u8)> = HashSet::new();
    let mut queue: VecDeque<(String, Cell, u8)> = VecDeque::new();
    for (map, cell) in seeds {
        let m = world.map(&map);
        if m.in_bounds(cell) && m.terrain_walkable(cell) && !m.water(cell) {
            let e = elevation_on(&world, &map, cell, 3);
            if seen.insert((map.clone(), cell, e)) {
                queue.push_back((map, cell, e));
            }
        }
    }
    let mut wet: Vec<String> = Vec::new();
    while let Some((map, cell, e)) = queue.pop_front() {
        for d in [NORTH, SOUTH, EAST, WEST] {
            if collision(&world, &map, cell, e, d) != Collision::None {
                continue;
            }
            let Some((to_map, to)) = world.destination(&map, cell.offset(d)) else { continue };
            let target = world.map(&to_map);
            if target.water(to) {
                wet.push(format!("{map} ({}, {}) {} -> {to_map} ({}, {}) at elevation {e}", cell.0, cell.1, d.0 * 2 + d.1, to.0, to.1));
                continue;
            }
            let e2 = elevation_on(&world, &to_map, to, e);
            if seen.insert((to_map.clone(), to, e2)) {
                queue.push_back((to_map, to, e2));
            }
        }
    }
    wet.sort();
    wet.dedup();
    assert!(wet.is_empty(), "a player on foot can walk into water ({} ways); first ones:\n{}", wet.len(), wet.iter().take(30).cloned().collect::<Vec<_>>().join("\n"));
}

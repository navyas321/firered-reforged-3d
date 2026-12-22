//! 0.18.2 puzzle-solving-tests: every puzzle's solving run, as rules on the field state with no window (the maps from the data, steps applied to
//! a `Game`). The expected cells and targets are the decomp's: its rules (cited at each test) or its map files (decomp_warps.rs).
//! The script-driven puzzles (cans, doors, switches, boulders) are in field_screen/puzzle_tests.rs, through FireRed's own scripts.
mod boulders;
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
/// it, as `arrival_cell` says), and a hole (MB_FALL_WARP) is a fall. D-1106: a warp event fires on arrival only on a warp tile or on an exit mat's side cell
/// (BL-3282; `Map::warp_taken_at`, FireRed's TryStartWarpEventScript, field_control_avatar.c 860): the cell a hole drops him on is plain floor with a warp
/// event (FireRed's dest_warp_id needs one there), and walked onto it takes him nowhere. These maps have 18 such cells, each where a hole of the world lands.
#[test]
fn every_warp_of_the_puzzle_maps_takes_him_where_the_decomp_says() {
    let world = world();
    let (mut walked, mut pads, mut falls) = (0, 0, 0);
    let mut landings: Vec<String> = Vec::new();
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
            // A directional stairs is stepped onto its own way (BUG-d65a974e).
            g.facing = map.warp_way(w).unwrap_or(g.facing);
            g.arrive(&world);
            walked += 1;
            if !map.fires(w) {
                // Where a hole drops him: he stays on the cell, and a hole of the world does lead there.
                assert_eq!((g.map.as_str(), g.position, g.fell), (id.as_str(), Cell(x, y), false), "{source}: the warp event at {x},{y} is no warp tile and takes him nowhere");
                let fallen_onto = world.maps.iter().any(|m| m.warps.iter().any(|h| m.behavior(h.at) == MB_FALL_WARP && h.map == id && h.to == Cell(x, y)));
                assert!(fallen_onto, "{source}: {x},{y} is where a hole lands");
                landings.push(format!("{source} {x},{y}"));
                continue;
            }
            let (cell, _) = arrival_cell(&world, &dest_id, Cell(dx, dy));
            assert_eq!((g.map.as_str(), g.position), (dest_id.as_str(), if dest_id == id { Cell(dx, dy) } else { cell }), "{source}: the warp at {x},{y}");
            assert_eq!(g.fell, map.behavior(Cell(x, y)) == MB_FALL_WARP, "{source}: a hole is a fall, {x},{y}");
            pads += usize::from(dest_id == id);
            falls += usize::from(map.behavior(Cell(x, y)) == MB_FALL_WARP);
        }
    }
    assert!(walked >= 300 && pads >= 37 && falls >= 31, "the warps were walked: {walked}, {pads} pads, {falls} falls");
    landings.sort();
    assert_eq!(
        landings,
        [
            "PokemonMansion_1F 19,22",
            "PokemonMansion_1F 20,22",
            "PokemonMansion_2F 27,17",
            "SeafoamIslands_B1F 21,8",
            "SeafoamIslands_B1F 29,8",
            "SeafoamIslands_B2F 22,7",
            "SeafoamIslands_B2F 29,8",
            "SeafoamIslands_B3F 23,9",
            "SeafoamIslands_B3F 24,9",
            "SeafoamIslands_B4F 8,17",
            "SeafoamIslands_B4F 9,17",
            "SixIsland_DottedHole_1F 6,7",
            "SixIsland_DottedHole_B1F 6,7",
            "SixIsland_DottedHole_B2F 6,7",
            "SixIsland_DottedHole_B3F 6,7",
            "SixIsland_DottedHole_B4F 6,7",
            "SixIsland_DottedHole_SapphireRoom 5,9",
            "VictoryRoad_2F 34,19",
        ],
        "the 18 cells where a hole lands, each a warp event on no warp tile"
    );
}

/// D-1106 over the whole world: a warp event fires on arrival only on a warp tile or on an exit mat's side cell (BL-3282). The FireRed warp events on a cell
/// the map ships open that are neither are exactly the 18 where a hole lands and three ways in that FireRed never walks back through (the Game Corner's third
/// mat cell, Lance's room's way in from Agatha's, the Hall of Fame's from the Champion's); a step onto each leaves him there. Each of those three rooms is still
/// entered by the warp FireRed uses, and each fall from a hole still lands where its warp says.
#[test]
fn a_warp_event_fires_on_arrival_only_on_a_warp_tile_or_an_exit_mats_side_cell() {
    let world = world();
    let mut inert: Vec<String> = Vec::new();
    for m in &world.maps {
        for w in m.warps.iter().filter(|w| !m.fires(w)) {
            assert!(w.source_index != LANE && m.shipped_walkable(w.at) && !warp_tile(m.behavior(w.at)), "{} {:?}", m.id, w.at);
            let mut g = Game::new(&world, &m.id);
            g.position = w.at;
            g.arrive(&world);
            assert_eq!((g.map.as_str(), g.position), (m.id.as_str(), w.at), "{}: the warp event at {:?} takes him nowhere", m.id, w.at);
            inert.push(format!("{} {},{}", m.id, w.at.0, w.at.1));
        }
        // Every hole falls where its warp says, onto a cell he then stands on.
        for h in m.warps.iter().filter(|h| m.behavior(h.at) == MB_FALL_WARP) {
            let mut g = Game::new(&world, &m.id);
            g.position = h.at;
            g.arrive(&world);
            let lands = if h.map == m.id { h.to } else { arrival_cell(&world, &h.map, h.to).0 };
            assert_eq!((g.map.as_str(), g.position, g.fell), (h.map.as_str(), lands, true), "{} {:?}: the fall", m.id, h.at);
        }
    }
    inert.sort();
    assert_eq!(inert.len(), 21, "{inert:#?}");
    for three in ["celadon_game_corner 11,13", "league_lance 23,13", "hall_of_fame 5,12"] {
        assert!(inert.iter().any(|c| c == three), "{three}: {inert:#?}");
    }
    // The ways in FireRed uses: Celadon City's door to the Game Corner's mat, Agatha's door (shipped shut, opened by her script) to Lance's room, the Champion's
    // cave door to the Hall of Fame. Each fires, and an exit mat's side cell (the Game Corner's (10, 13), Red's house's (5, 8)) still does.
    for (from, into) in [("celadon", "celadon_game_corner"), ("league_agatha", "league_lance"), ("league_champion", "hall_of_fame")] {
        let m = world.map(from);
        let way = m.warps.iter().find(|w| w.map == into).unwrap_or_else(|| panic!("{from} has no way into {into}"));
        assert!(m.fires(way), "{from} {:?}: the way into {into} fires", way.at);
    }
    for (id, side) in [("celadon_game_corner", Cell(10, 13)), ("home", Cell(5, 8))] {
        let m = world.map(id);
        assert!(!warp_tile(m.behavior(side)) && m.warp_taken_at(side).is_some(), "{id} {side:?}: an exit mat's side cell fires (BL-3282)");
    }
}

mod boulder_tests {
    use super::boulders::*;
    use super::*;

    /// Victory Road (data/maps/VictoryRoad_1F, _2F, _3F: boulders and MB_STRENGTH_BUTTON switches): a boulder can be pushed onto every switch of each floor.
    /// A search over all of a floor's boulders at once is beyond the solver's limit on 3F (its rooms are large, and the game's step_elevation lets the player
    /// over its elevation-0 cells between levels 3 and 4), so each switch is asked of one boulder at a time, as the Tanoby Key test does
    /// (`Floor::one_boulder_reaches`: the other boulders are walls that stay where they are), from every way in of the floor.
    #[test]
    fn every_victory_road_switch_can_be_pressed_by_a_boulder() {
        let world = world();
        for floor in ["victory_road_1f", "victory_road_2f", "victory_road_3f"] {
            let f = Floor::new(&world, floor);
            let mut ways: Vec<Cell> = Vec::new();
            for w in &f.map().warps {
                let from = entrance(&world, floor, w.at);
                if !ways.contains(&from) {
                    ways.push(from);
                }
            }
            for b in buttons(f.map()) {
                let pressed = ways.iter().any(|from| f.one_boulder_reaches(*from, b));
                assert!(pressed, "{floor}: no boulder alone can be pushed onto the switch at {b:?} from any way in (tried {ways:?})");
            }
        }
    }

    /// Seafoam Islands (data/maps/SeafoamIslands_1F..B3F): each hole of the floors takes a boulder the player pushes in (the other hole kept shut to ask for this
    /// one), and a boulder that goes down is a boulder the floor below shows (the reveal flags: actors.rs boulders_through_holes, tested there).
    #[test]
    fn every_seafoam_hole_can_be_plugged_by_a_boulder() {
        let world = world();
        for floor in ["seafoam_islands_1f", "seafoam_islands_b1f", "seafoam_islands_b2f", "seafoam_islands_b3f"] {
            let all = holes(Floor::new(&world, floor).map());
            assert_eq!(all.len(), 2, "{floor}: two holes");
            for h in &all {
                let f = Floor::new(&world, floor).forbidding(all.iter().copied().filter(|o| o != h).collect());
                let n = f.boulder_count();
                let pushes = f.solve_from_any_way_in(&world, &|_, boulders, _| boulders.len() < n);
                assert!(pushes.is_some(), "{floor}: no boulder can be pushed down the hole at {h:?}");
            }
        }
    }

    /// Tanoby Key (data/maps/SevenIsland_SevaultCanyon_TanobyKey: seven boulders, seven floor switches in the room): every boulder can be pushed onto its own switch.
    /// Searching all seven boulders at once is far beyond the solver's limit, so the room is solved by the rule `plug_switches_one_at_a_time` states: one
    /// boulder at a time to a switch, the others walls, a boulder on a switch not moved again. The test starts at the room's door; the canyon's own way in
    /// (SURF and CUT) is not something `collision` models, so it is not part of this run.
    #[test]
    fn the_seven_boulders_of_tanoby_key_can_each_be_pushed_onto_a_switch() {
        let world = world();
        let f = Floor::new(&world, "tanoby_key");
        let mut switches = buttons(f.map());
        assert_eq!((f.boulder_count(), switches.len()), (7, 7), "seven boulders, seven switches");
        let first = entrance(&world, "tanoby_key", f.map().warps[0].at);
        let plan = f.plug_switches_one_at_a_time(first).expect("an order of pushes that puts every boulder on a switch");
        assert_eq!(plan.len(), 7);
        let mut boulders: Vec<usize> = plan.iter().map(|p| p.0).collect();
        boulders.sort();
        assert_eq!(boulders, (0..7).collect::<Vec<_>>(), "each boulder once");
        let mut taken: Vec<Cell> = plan.iter().map(|p| p.1).collect();
        taken.sort_by_key(|c| (c.0, c.1));
        switches.sort_by_key(|c| (c.0, c.1));
        assert_eq!(taken, switches, "each switch once");
        assert!(plan.iter().all(|p| p.2 > 0), "every boulder had to be pushed: none starts on a switch");
        // The solution found (the first by the search order: boulders in the table's order, switches by column then row) is 32 pushes, and ends with all seven switches pressed.
        assert_eq!(plan.iter().map(|p| p.2).sum::<usize>(), 32, "the pushes of the solution found");
    }

    /// The pushes it takes the player, arriving on the floor `id` by its warp at `way_in`, to reach the warp at `exit` (the boulders pushed as the rules
    /// allow, the rocks, trees and items cleared on the way), None when no way is open. A warp on a cell nobody can stand on (a cave mouth a story script
    /// opens, setmetatile) is reached from a cell beside it.
    fn pushes_to_exit(world: &World, f: &Floor, id: &str, way_in: Cell, exit: Cell) -> Option<usize> {
        let first = entrance(world, id, way_in);
        let to = entrance(world, id, exit);
        let shut = !f.map().terrain_walkable(exit);
        f.solve(first, &|_, _, reach| reach.iter().any(|(c, _)| *c == exit || *c == to || (shut && [NORTH, SOUTH, EAST, WEST].iter().any(|d| exit.offset(*d) == *c))))
    }

    /// Mt. Ember (RubyPath B2F and B3F, the Summit) and Ruin Valley (data/maps/MtEmber_*, SixIsland_RuinValley; Sevault Canyon's way on is over water, SURF's, not the boulders): with the
    /// boulders pushed as the rules allow (and the rocks of the Ruby Path smashed), every warp of the floor can be walked to from the first way in, so no boulder shuts a way for good.
    #[test]
    fn every_exit_of_the_boulder_floors_can_be_reached_with_pushes() {
        let world = world();
        for floor in ["mt_ember_ruby_path_b2f", "mt_ember_ruby_path_b3f", "mt_ember_summit", "ruin_valley"] {
            let f = Floor::new(&world, floor);
            assert!(f.boulder_count() > 0, "{floor}: boulders");
            let warps: Vec<Cell> = f.map().warps.iter().map(|w| w.at).collect();
            for exit in &warps[1..] {
                let pushes = pushes_to_exit(&world, &f, floor, warps[0], *exit);
                assert!(pushes.is_some(), "{floor}: the warp at {exit:?} cannot be reached from the first way in {:?}", warps[0]);
            }
        }
    }

    /// Mt. Ember's exterior (data/maps/MtEmber_Exterior: five boulders, six rocks for ROCK SMASH and three item balls, which are picked up and so gone): from the
    /// way in at Kindle Road every exit on the lower half of the mountain is open, and from the Summit Path's way out the Summit's. The Rocket grunts of the Ruby Path's
    /// mouth (FLAG_HIDE_MT_EMBER_EXTERIOR_ROCKETS) are the story's and the game's world leaves them out (it holds the objects always there): the mouth (42,39) is a wall until
    /// the story's script opens it, when the grunts are gone, and it is reached from the cell beside it. The two halves are not joined by this map: that way is through the Summit Path (the next test).
    #[test]
    fn mt_embers_exterior_has_a_way_to_each_exit_by_pushes_smashes_and_pickups() {
        let world = world();
        let f = Floor::new(&world, "mt_ember_exterior");
        assert_eq!((f.boulder_count(), f.breakable_count()), (5, 9), "five boulders; six rocks and three item balls");
        let (kindle, kindle_2, summit_path, summit_path_out, summit, ruby_path) = (Cell(28, 48), Cell(29, 48), Cell(14, 24), Cell(39, 19), Cell(29, 7), Cell(42, 39));
        for at in [kindle, kindle_2, summit_path, summit_path_out, summit, ruby_path] {
            assert!(f.map().warps.iter().any(|w| w.at == at), "the exterior has a warp at {at:?}");
        }
        assert!(!f.map().terrain_walkable(ruby_path), "the Ruby Path's mouth is a wall until the story opens it");
        for exit in [kindle_2, summit_path, ruby_path] {
            assert!(pushes_to_exit(&world, &f, "mt_ember_exterior", kindle, exit).is_some(), "the warp at {exit:?} cannot be reached from Kindle Road");
        }
        assert!(pushes_to_exit(&world, &f, "mt_ember_exterior", kindle, summit_path).unwrap() > 0, "the way to the Summit Path takes boulder pushes");
        assert!(pushes_to_exit(&world, &f, "mt_ember_exterior", summit_path_out, summit).is_some(), "the Summit cannot be reached from the Summit Path's way out");
        // The halves are two: the map alone does not take the player from one to the other.
        assert!(pushes_to_exit(&world, &f, "mt_ember_exterior", kindle, summit_path_out).is_none(), "the lower half does not reach the Summit Path's way out");
        assert!(pushes_to_exit(&world, &f, "mt_ember_exterior", kindle, summit).is_none(), "the lower half does not reach the Summit");
    }

    /// The way up Mt. Ember to the Summit: Kindle Road to the Summit Path's 1F, 2F (nine rocks to smash) and 3F, out onto the upper half of the exterior and on to
    /// the Summit. Each floor's exit is reached from its way in, and each exit is the next floor's way in (the map's own warps).
    #[test]
    fn the_way_up_mt_ember_to_the_summit_is_open_floor_by_floor() {
        let world = world();
        let legs = [
            ("mt_ember_exterior", Cell(28, 48), Cell(14, 24)),
            ("mt_ember_summit_path_1f", Cell(2, 15), Cell(11, 1)),
            ("mt_ember_summit_path_2f", Cell(8, 39), Cell(39, 6)),
            ("mt_ember_summit_path_3f", Cell(2, 4), Cell(11, 8)),
            ("mt_ember_exterior", Cell(39, 19), Cell(29, 7)),
        ];
        for (i, (floor, way_in, exit)) in legs.iter().enumerate() {
            let f = Floor::new(&world, floor);
            assert!(pushes_to_exit(&world, &f, floor, *way_in, *exit).is_some(), "{floor}: the warp at {exit:?} cannot be reached from the way in {way_in:?}");
            let warp = f.map().warps.iter().find(|w| w.at == *exit).unwrap_or_else(|| panic!("{floor}: no warp at {exit:?}"));
            match legs.get(i + 1) {
                Some((next, next_in, _)) => assert_eq!((warp.map.as_str(), warp.to), (*next, *next_in), "{floor}: the warp at {exit:?} leads on"),
                None => assert_eq!(warp.map, "mt_ember_summit", "{floor}: the last warp is the Summit's"),
            }
        }
    }

    /// The way down Mt. Ember to the RUBY: Kindle Road to the Ruby Path's mouth, then 1F, B1F, B2F (three boulders), B3F (four), B4F and B5F, where the RUBY lies at (7, 7).
    /// Each floor's exit is reached from its way in, each exit is the next floor's way in (the map's own warps), and the last floor reaches a cell beside the ball.
    #[test]
    fn the_way_down_mt_ember_to_the_ruby_is_open_floor_by_floor() {
        let world = world();
        let legs = [
            ("mt_ember_exterior", Cell(28, 48), Cell(42, 39)),
            ("mt_ember_ruby_path_1f", Cell(22, 17), Cell(1, 1)),
            ("mt_ember_ruby_path_b1f", Cell(9, 21), Cell(6, 1)),
            ("mt_ember_ruby_path_b2f", Cell(1, 7), Cell(13, 9)),
            ("mt_ember_ruby_path_b3f", Cell(1, 4), Cell(5, 19)),
            ("mt_ember_ruby_path_b4f", Cell(4, 2), Cell(14, 14)),
        ];
        for (i, (floor, way_in, exit)) in legs.iter().enumerate() {
            let f = Floor::new(&world, floor);
            assert!(pushes_to_exit(&world, &f, floor, *way_in, *exit).is_some(), "{floor}: the warp at {exit:?} cannot be reached from the way in {way_in:?}");
            let warp = f.map().warps.iter().find(|w| w.at == *exit).unwrap_or_else(|| panic!("{floor}: no warp at {exit:?}"));
            match legs.get(i + 1) {
                Some((next, next_in, _)) => assert_eq!((warp.map.as_str(), warp.to), (*next, *next_in), "{floor}: the warp at {exit:?} leads on"),
                None => assert_eq!((warp.map.as_str(), warp.to), ("mt_ember_ruby_path_b5f", Cell(11, 7)), "{floor}: the last warp is B5F's"),
            }
        }
        let f = Floor::new(&world, "mt_ember_ruby_path_b5f");
        // (World::load leaves out what a flag hides, the RUBY's ball among them: its cell is pret's MtEmber_RubyPath_B5F object.)
        let ball = Cell(7, 7);
        let first = entrance(&world, "mt_ember_ruby_path_b5f", Cell(11, 7));
        assert!(f.solve(first, &|_, _, reach| reach.iter().any(|(c, _)| [NORTH, SOUTH, EAST, WEST].iter().any(|d| ball.offset(*d) == *c))).is_some(), "B5F: no way from the stairs to a cell beside the RUBY at {ball:?}");
    }

    /// Seafoam Islands through the real path (#674 only proves a plan exists): for each hole of each floor the solver's pushes are made by the player,
    /// each as the keys the game reads (`Game::tick`, STRENGTH on, the walk to the cell behind the boulder and the key into it: `Game::push_boulder`),
    /// and at the end the boulder that the last push put on that hole is gone (every boulder was there before that push).
    #[test]
    fn every_seafoam_hole_is_plugged_by_walking_and_pushing_through_the_game() {
        let world = world();
        for floor in ["seafoam_islands_1f", "seafoam_islands_b1f", "seafoam_islands_b2f", "seafoam_islands_b3f"] {
            let all = holes(Floor::new(&world, floor).map());
            for h in &all {
                let f = Floor::new(&world, floor).forbidding(all.iter().copied().filter(|o| o != h).collect());
                let n = f.boulder_count();
                let (from, plan) = f.plan_from_any_way_in(&world, &|_, boulders, _| boulders.len() < n).unwrap_or_else(|| panic!("{floor}: no plan for the hole at {h:?}"));
                let mut real = Real::new(&f, &world, from);
                assert_eq!(real.boulders(), n, "{floor}: the boulders of the floor");
                // Only the hole at `h` is open: the last push is the one that puts a boulder on it, and until then every boulder is there.
                let (last, before) = plan.split_last().unwrap_or_else(|| panic!("{floor}: the plan for the hole at {h:?} has no push"));
                let sorted = |mut cells: Vec<Cell>| {
                    cells.sort_by_key(|c| (c.1, c.0));
                    cells
                };
                for (at, d) in before {
                    // The boulders after the push are the boulders before it with the pushed one a cell on, and none has fallen.
                    let mut expected = real.boulder_cells();
                    let i = expected.iter().position(|c| c == at).unwrap_or_else(|| panic!("{floor}: no boulder at {at:?} before the push {d:?}"));
                    expected[i] = at.offset(*d);
                    let fell = real.push(*at, *d);
                    assert_eq!(fell, None, "{floor}: a boulder fell before the last push (the hole at {h:?}), at the push {at:?} {d:?}");
                    assert_eq!(real.boulder_cells(), sorted(expected), "{floor}: the push {at:?} {d:?} moved the pushed boulder one cell and no other");
                }
                assert_eq!(last.0.offset(last.1), *h, "{floor}: the last push puts the boulder on the hole at {h:?}");
                let mut expected = real.boulder_cells();
                let i = expected.iter().position(|c| *c == last.0).unwrap_or_else(|| panic!("{floor}: no boulder at {:?} before the last push", last.0));
                expected.remove(i);
                let fell = real.push(last.0, last.1);
                assert_eq!(fell, Some(*h), "{floor}: the boulder that went down the hole at {h:?} after {} pushes is the one pushed onto it", plan.len());
                assert_eq!(real.boulder_cells(), sorted(expected), "{floor}: every other boulder stays where it was");
            }
        }
    }

    /// Mt. Ember (RubyPath B2F and B3F, the Summit) and Ruin Valley through the real path: for each exit of the floor the solver's pushes are made by the
    /// player through `Game::tick` with STRENGTH on, and then he walks out through that exit by his own keys. An exit is a warp: the step onto it
    /// takes him through (a ladder's cell is the cell one arrives on from it, and nobody stands on it by walking), so the walk ends where that warp
    /// leads, on the map it names; only a walk that leaves this floor by that warp ends there.
    #[test]
    fn every_exit_of_the_boulder_floors_is_walked_to_after_the_pushes_through_the_game() {
        let world = world();
        for floor in ["mt_ember_ruby_path_b2f", "mt_ember_ruby_path_b3f", "mt_ember_summit", "ruin_valley"] {
            let f = Floor::new(&world, floor);
            let first = entrance(&world, floor, f.map().warps[0].at);
            for w in f.map().warps.iter().skip(1) {
                let (target, to) = (w.at, entrance(&world, floor, w.at));
                let plan = f.plan(first, &|_, _, reach| reach.iter().any(|(c, _)| *c == to)).unwrap_or_else(|| panic!("{floor}: no plan to {target:?}"));
                let mut real = Real::new(&f, &world, first);
                for (at, d) in &plan {
                    real.push(*at, *d);
                }
                // Where the exit's warp puts him (Game::arrive: its cell on the map it names, a door's a cell off it).
                let (beyond, lands) = (w.map.as_str(), entrance(&world, &w.map, w.to));
                let keys = real.walk(&|g| g.map == beyond && g.position == lands).unwrap_or_else(|| panic!("{floor}: after {} pushes there is no way out through the exit at {target:?}", plan.len()));
                real.press_keys(&keys);
                assert_eq!((real.game.map.as_str(), real.game.position), (beyond, lands), "{floor}: he walked out through the exit at {target:?} (the cell {to:?}) to {beyond} {lands:?}");
            }
        }
    }
}

/// The Fuchsia Gym's unseen walls (data/layouts/FuchsiaCity_Gym/map.bin: the walls are collision bits in the map, drawn as floor): every cell of the gym is
/// as the layout has it (metatile and collision), and KOGA is reachable from the door by the cells the layout leaves open.
#[test]
fn the_fuchsia_gyms_unseen_walls_are_the_layouts_and_leave_a_way_to_koga() {
    let world = world();
    let id = id_of(&world, "FuchsiaCity_Gym");
    let map = world.map(&id);
    let bin = std::fs::read(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("reference/pokefirered/data/layouts/FuchsiaCity_Gym/map.bin"));
    let Ok(bin) = bin else {
        assert!(std::env::var_os("CI").is_none(), "the pinned decomp is missing in CI");
        return;
    };
    let (w, h) = (15usize, 23usize);
    assert_eq!((map.width(), map.height()), (w, h));
    assert_eq!(bin.len(), w * h * 2, "map.bin: 15 x 23 blocks of two bytes");
    let mut walls = 0;
    for y in 0..h {
        for x in 0..w {
            let block = u16::from_le_bytes([bin[(y * w + x) * 2], bin[(y * w + x) * 2 + 1]]);
            let c = Cell(x as i32, y as i32);
            assert_eq!(map.cell(c) & 0x3ff, block & 0x3ff, "the metatile at {c:?}");
            assert_eq!(map.terrain_walkable(c), (block >> 10) & 3 == 0, "the collision at {c:?} (FireRed's block {block:#06x})");
            walls += usize::from((block >> 10) & 3 != 0);
        }
    }
    assert!(walls > 100, "the gym's walls, seen and unseen: {walls}");
    // The way from the door to KOGA, by the cells that are open (his own cell is the trainer's: the one in front of him counts).
    let door = map.warps.iter().find(|w| w.map == id_of(&world, "FuchsiaCity")).expect("the door").at;
    let koga = map.npcs.iter().find(|n| n.script.contains("Koga")).expect("KOGA").at;
    let mut seen = std::collections::HashSet::from([door]);
    let mut queue = vec![door];
    while let Some(p) = queue.pop() {
        for d in [NORTH, SOUTH, EAST, WEST] {
            let q = p.offset(d);
            if map.terrain_walkable(q) && seen.insert(q) {
                queue.push(q);
            }
        }
    }
    assert!([NORTH, SOUTH, EAST, WEST].iter().any(|d| seen.contains(&koga.offset(*d))), "a way from the door {door:?} to KOGA at {koga:?}");
}

/// The Dotted Hole's four falls on each floor (data/maps/SixIsland_DottedHole_B1F..B4F: four MB_FALL_WARP holes, one onward, the three others back to 1F), walked
/// through the game's own arrival: following each floor's onward hole from B1F reaches the Sapphire Room, any other hole is 1F's (6, 7).
#[test]
fn each_floor_of_the_dotted_hole_has_four_falls_and_one_goes_on() {
    let world = world();
    // (floor, the onward hole, where it lands) from each floor's map.json: B1F (6,1) -> B2F (6,7); B2F (1,5) -> B3F (6,7); B3F (11,5) -> B4F (6,7); B4F (6,9) -> SapphireRoom (5,9).
    let chain = [("SixIsland_DottedHole_B1F", Cell(6, 1), "SixIsland_DottedHole_B2F", Cell(6, 7)), ("SixIsland_DottedHole_B2F", Cell(1, 5), "SixIsland_DottedHole_B3F", Cell(6, 7)), ("SixIsland_DottedHole_B3F", Cell(11, 5), "SixIsland_DottedHole_B4F", Cell(6, 7)), ("SixIsland_DottedHole_B4F", Cell(6, 9), "SixIsland_DottedHole_SapphireRoom", Cell(5, 9))];
    for (floor, onward, next, lands) in chain {
        let id = id_of(&world, floor);
        let m = world.map(&id);
        let falls: Vec<Cell> = m.warps.iter().filter(|w| m.behavior(w.at) == MB_FALL_WARP).map(|w| w.at).collect();
        assert_eq!(falls.len(), 4, "{floor}: four falls");
        assert!(falls.contains(&onward), "{floor}: the onward hole is one of them");
        for at in falls {
            let mut g = Game::new(&world, &id);
            g.position = at;
            g.arrive(&world);
            let (map_ok, cell) = if at == onward { (id_of(&world, next), arrival_cell(&world, &id_of(&world, next), lands).0) } else { (id_of(&world, "SixIsland_DottedHole_1F"), arrival_cell(&world, &id_of(&world, "SixIsland_DottedHole_1F"), Cell(6, 7)).0) };
            assert_eq!((g.map.as_str(), g.position), (map_ok.as_str(), cell), "{floor}: the hole at {at:?}");
            assert!(g.fell, "{floor}: {at:?} is a fall");
        }
    }
}

/// The Lost Cave's rooms (data/maps/FiveIsland_LostCave_*/map.json): from the entrance, following the doors the decomp has reaches every room, Room10 (the way
/// to LADY SELPHY) and Room14 among them, and the way out is the entrance's.
#[test]
fn every_room_of_the_lost_cave_can_be_reached_from_the_entrance() {
    let mut seen = std::collections::HashSet::from(["FiveIsland_LostCave_Entrance"]);
    let mut queue = vec!["FiveIsland_LostCave_Entrance"];
    while let Some(room) = queue.pop() {
        let Some((_, rows)) = decomp_warps::WARPS.iter().find(|(m, _)| *m == room) else { continue };
        for r in *rows {
            if r.2.starts_with("FiveIsland_LostCave") && seen.insert(r.2) {
                queue.push(r.2);
            }
        }
    }
    for n in 1..=14 {
        let room = format!("FiveIsland_LostCave_Room{n}");
        assert!(seen.iter().any(|s| *s == room), "{room} is not reached from the entrance");
    }
    let (_, exit) = decomp_warps::WARPS.iter().find(|(m, _)| *m == "FiveIsland_LostCave_Entrance").unwrap();
    assert!(exit.iter().any(|r| !r.2.starts_with("FiveIsland_LostCave")), "the entrance leads out of the cave");
}

/// One key press on the ice, settled: the step, and the slide the ice adds (ForcedMovement_Slip), until he is his own again.
fn press_on_ice(world: &World, game: &Game, d: Cell) -> Game {
    let mut g = game.clone();
    g.facing = d;
    g.continuous = true;
    // From land at the water's edge SURF jumps onto the water (UseSurfEffect), and a surfer at land's edge jumps onto it (stop_surfing): a step of the field
    // screen, not of `tick`, so the walk asks for them as the player does.
    if g.surf.is_none() {
        g.start_surf(world, crate::surf::Surfer { species: 131, slot: 0, pid: 0 });
    } else {
        g.stop_surfing(world, d);
    }
    g.tick(world, Input { direction: Some(d), run: false, interact: false });
    let mut ticks = 0;
    while g.motion.is_some() || g.slip {
        g.tick(world, Input { direction: Some(d), run: false, interact: false });
        ticks += 1;
        assert!(ticks < 4000, "the ice never lets him go from {:?} {:?}", game.map, game.position);
    }
    g
}

/// icefall-puzzle-test: the Icefall Cave's ice walked through the game's own step (`Game::tick`: collisions, warps, the slide on B1F's ice) and FireRed's own ice
/// rule for 1F's thin ice (`specials_rest::ice_step`: a first step cracks it, a second breaks it, and the map's OnFrame script falls him through the hole to
/// B1F at the cell he stands on, scripts.inc FallDownHole: warphole). Breadth first from the cave's entrance over (map, cell, which thin ice is cracked):
/// a way exists to a cell beside the HM07 ball on 1F, and from there a way back out to the entrance map; every fall lands on a cell B1F lets him stand on.
#[test]
fn the_icefall_caves_ice_can_be_walked_to_the_hm07_ball_and_back_out() {
    use crate::specials_rest::{ice_step, IceStep, ICEFALL_1F, ICE_COORDS};
    use std::collections::{HashMap, VecDeque};
    let world = world();
    let (entrance, f1, b1) = (id_of(&world, "FourIsland_IcefallCave_Entrance"), id_of(&world, "FourIsland_IcefallCave_1F"), id_of(&world, "FourIsland_IcefallCave_B1F"));
    assert_eq!(world.map(&f1).source, ICEFALL_1F);
    let ball = Cell(12, 16); // FourIsland_IcefallCave_1F map.json: the item ball of FourIsland_IcefallCave_1F_EventScript_ItemHM07
    let mut scratch = crate::core::State::new(&crate::core::Data::source(), 42, 1234);
    let mut falls: Vec<(Cell, Cell)> = Vec::new();
    type Key = (String, i32, i32, u16);
    let key = |g: &Game, mask: u16| -> Key { (g.map.clone(), g.position.0, g.position.1, mask) };
    // One press from a node: the game's own step, then the ice rule on 1F.
    let mut step = |g: &Game, mask: u16, d: Cell, falls: &mut Vec<(Cell, Cell)>| -> (Game, u16) {
        let mut next = press_on_ice(&world, g, d);
        let mut mask = mask;
        if next.map == f1 && next.position != g.position {
            for i in 0..ICE_COORDS.len() {
                scratch.events.flag_clear(i as u16 + 1);
                if mask & (1 << i) != 0 {
                    scratch.events.flag_set(i as u16 + 1);
                }
            }
            match ice_step(ICEFALL_1F, next.position, &mut scratch).unwrap() {
                IceStep::Nothing => {}
                IceStep::Cracks(c) => mask |= 1 << ICE_COORDS.iter().position(|(x, z)| Cell(*x, *z) == c).unwrap(),
                IceStep::Breaks(c) => {
                    falls.push((c, c));
                    next.map = b1.clone();
                    next.position = c;
                    next.elevation = world.map(&b1).elevation(c);
                    assert!(world.map(&b1).terrain_walkable(c), "the fall from the 1F ice at {c:?} lands on B1F's {c:?}, which is no floor");
                }
            }
        }
        (next, mask)
    };
    let search = |from: Game, from_mask: u16, goal: &dyn Fn(&Game) -> bool, step: &mut dyn FnMut(&Game, u16, Cell, &mut Vec<(Cell, Cell)>) -> (Game, u16), falls: &mut Vec<(Cell, Cell)>| -> Option<(Game, u16, usize)> {
        let mut seen: HashMap<Key, usize> = HashMap::new();
        let mut queue = VecDeque::new();
        seen.insert(key(&from, from_mask), 0);
        queue.push_back((from, from_mask, 0usize));
        while let Some((g, mask, n)) = queue.pop_front() {
            if goal(&g) {
                return Some((g, mask, n));
            }
            assert!(seen.len() < 400_000, "the search is out of hand");
            for d in [NORTH, SOUTH, EAST, WEST] {
                let (next, m2) = step(&g, mask, d, falls);
                let k = key(&next, m2);
                if !seen.contains_key(&k) {
                    seen.insert(k, n + 1);
                    queue.push_back((next, m2, n + 1));
                }
            }
        }
        let mut maps: Vec<&str> = seen.keys().map(|k| k.0.as_str()).collect();
        maps.sort();
        maps.dedup();
        eprintln!("icefall: the search ended with {} states on {maps:?}", seen.len());
        eprintln!("icefall: states {:?}", seen.keys().map(|k| (k.0.as_str(), k.1, k.2)).collect::<Vec<_>>());
        None
    };
    // The way in from Four Island's beach is over water: SURF is taken as known (the cave asks for it in FireRed too), a LAPRAS of the party's first slot.
    let mut start = Game::new(&world, &entrance);
    let beside_ball = |g: &Game| g.map == f1 && (g.position.0 - ball.0).abs() + (g.position.1 - ball.1).abs() == 1;
    let (at_ball, mask, presses) = search(start, 0, &beside_ball, &mut step, &mut falls).unwrap_or_else(|| panic!("no way from the entrance to a cell beside the HM07 ball at {ball:?} on 1F: a fault of our game"));
    eprintln!("icefall: the HM07 ball at {ball:?} is reached in {presses} presses, standing at {:?} (thin ice cracked: {mask:#b}); falls met in the search: {}", at_ball.position, falls.len());
    let back = |g: &Game| g.map == entrance;
    let (_, _, out) = search(at_ball, mask, &back, &mut step, &mut falls).unwrap_or_else(|| panic!("no way back out to the entrance from the HM07 ball"));
    eprintln!("icefall: and back out in {out} presses");
    assert!(!falls.is_empty(), "the search walked the thin ice: it met at least one fall");
    for (from, lands) in &falls {
        assert_eq!(from, lands, "a fall through 1F's ice at {from:?} lands on the same cell of B1F (warphole)");
    }
}

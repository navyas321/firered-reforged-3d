//! Made worlds for the tests of the field's mechanics: places of FireRed's laid on zones made from their own grids, as
//! tools/letsgo/layers/small_world.py makes them (world_zone.rs reads the zone, world_layer.rs lays the place). Nothing of Let's Go's.
use crate::world_layer::{self, Act, Layer};
use crate::world_zone::{Door, PlaceSource, Side, Spot, Zone, ZonePlaces};
use crate::{Cell, Map, World, surfable_behavior};
use std::collections::HashMap;

/// `m` as a zone, its grid `by` cells further (a blank margin), so that a cell the layer failed to move is seen.
fn zone(m: &Map, by: Cell) -> Zone {
    let on = |x: usize, y: usize| Cell(x as i32 + by.0, y as i32 + by.1);
    let mut zone = Zone { zone: m.id.clone(), kind: if m.indoor { "room" } else { "town" }.into(), ..Default::default() };
    let width = m.width() + by.0 as usize;
    zone.cells = vec![" ".repeat(width); by.1 as usize];
    for y in 0..m.height() {
        let mut row = " ".repeat(by.0 as usize);
        for x in 0..m.width() {
            let at = Cell(x as i32, y as i32);
            let walked = m.terrain_walkable(at) || m.warps.iter().any(|w| w.at == at);
            let b = m.behavior(at);
            row.push(match b {
                0x38 => '>',
                0x39 => '<',
                0x3a => '^',
                0x3b => 'v',
                b if surfable_behavior(b) && walked => '~',
                _ if walked => '.',
                _ => '#',
            });
            if walked && b == 0x02 {
                zone.grass.push(on(x, y));
            }
            let mover = match b {
                0x56 => Some((0, 0)),
                0x57 => Some((0, 1)),
                0x55 => Some((0, 2)),
                0x54 => Some((0, 3)),
                0x58 => Some((0, 4)),
                0x23 => Some((2, 0)),
                _ => None,
            };
            if let Some((floor, way)) = mover {
                zone.spots.push(Spot { id: String::new(), kind: "mover".into(), cell: on(x, y), facing: None, way, floor });
            }
        }
        zone.cells.push(row);
    }
    zone.heights = zone.cells.iter().map(|r| vec![0; r.len()]).collect();
    let side = |c: Cell| match (c.0, c.1) {
        (0, -1) => Side::North,
        (1, 0) => Side::East,
        (-1, 0) => Side::West,
        _ => Side::South,
    };
    // (A place read from world.json alone holds no door faces: the way is then southward.)
    zone.doors = m.warps.iter().enumerate().map(|(n, w)| {
        let face = m.door_faces.get(n).copied().unwrap_or(Cell(0, 1));
        let dir = match m.behavior(w.at) {
            0x62 => Some(Side::East),
            0x63 => Some(Side::West),
            0x64 => Some(Side::North),
            0x65 => Some(Side::South),
            _ => None,
        };
        Door { cells: vec![w.at.offset(by)], dir, to: w.map.clone(), arrive: w.to.offset(by), face: side(face) }
    }).collect();
    zone
}

/// The layer of `m` on its zone: every event `by` cells further, and FireRed's switches, holes, counters' PC by their behaviour.
fn layer(m: &Map, by: Cell) -> Layer {
    let acts = (0..m.height()).flat_map(|y| (0..m.width()).map(move |x| Cell(x as i32, y as i32)))
        .filter(|c| matches!(m.behavior(*c), 0x20 | 0x66 | 0x83)).map(|c| Act { cell: c.offset(by), behavior: m.behavior(c) }).collect();
    let named = (0..m.height() as i32).flat_map(|y| (0..m.width() as i32).map(move |x| [x, y, x + by.0, y + by.1])).collect();
    Layer { zone: m.id.clone(), firered: m.id.clone(), named, acts, ..Default::default() }
}

/// `present` with `places` laid on zones of their own grids; every other place stands as it is (D-1543).
pub fn laid(present: &World, places: &[&str], by: Cell) -> World {
    laid_with(present, places, by, &|_| ())
}

/// `laid`, each layer changed by `edit` before it is laid.
pub fn laid_with(present: &World, places: &[&str], by: Cell, edit: &dyn Fn(&mut Layer)) -> World {
    let of = |id: &&str| present.maps.iter().find(|m| m.id == *id).unwrap_or_else(|| panic!("no map {id}"));
    // A door to a place that is not laid is that way's own (world_layer's old ways), so the zone holds none.
    let zones: Vec<Zone> = places.iter().map(|id| {
        let mut z = zone(of(id), by);
        z.doors.retain(|d| places.contains(&d.to.as_str()));
        z
    }).collect();
    let layers = places.iter().map(|id| {
        let mut l = layer(of(id), by);
        edit(&mut l);
        l
    }).collect();
    let zones = ZonePlaces(zones).world(&|_, _| true).expect("the zones hold together");
    world_layer::lay(zones, layers, present, &HashMap::new(), &HashMap::new()).expect("the layers lay")
}

/// A made-up zone in the small world's form, nothing of FireRed's grid in it: a ledge with a higher floor above it, a spinner,
/// ice, two pads, and a door into a lift car whose own FireRed lift is laid on a second made-up zone.
pub fn yard(present: &World) -> World {
    let grid = |id: &str, kind: &str, rows: &[&str]| Zone { zone: id.into(), kind: kind.into(), cells: rows.iter().map(|r| r.to_string()).collect(),
        heights: rows.iter().map(|r| vec![0; r.len()]).collect(), ..Default::default() };
    let mut yard = grid("yard", "town", &[".........", "vvv......", ".........", ".........", ".........", ".........", ".........", ".....~~~.", "........."]);
    yard.heights[0] = vec![100; 9];
    let mover = |cell, way, floor| Spot { id: String::new(), kind: "mover".into(), cell, facing: None, way, floor };
    yard.grass = vec![Cell(6, 1), Cell(7, 1)];
    yard.spots = vec![mover(Cell(2, 4), 3, 0), mover(Cell(5, 4), 4, 0)];
    yard.spots.extend([2, 3, 4, 5].map(|x| mover(Cell(x, 6), 0, 2)));
    let door = |at, to: &str, arrive| Door { cells: vec![at], dir: None, to: to.into(), arrive, face: Side::South };
    yard.doors = vec![door(Cell(1, 8), "yard", Cell(7, 8)), door(Cell(7, 8), "yard", Cell(1, 8)), door(Cell(8, 3), "shaft", Cell(4, 3))];
    let shaft = grid("shaft", "room", &[".......", ".....#.", ".......", ".......", ".......", ".......", "......."]);
    let mut shaft = shaft;
    shaft.doors = vec![door(Cell(1, 1), "yard", Cell(4, 1))];
    let car = Layer { zone: "shaft".into(), firered: "silph_co_elevator".into(), named: vec![[2, 5, 4, 3]],
        // (and a hole, as FireRed's floors have them)
        acts: vec![Act { cell: Cell(1, 1), behavior: 0x66 }],
        gates: vec![world_layer::Gate { cells: vec![Cell(5, 1)], model: None, at: [0.; 3], turn: 0., opens: vec![] }], ..Default::default() };
    let zones = ZonePlaces(vec![yard, shaft]).world(&|_, _| true).expect("the zones hold together");
    world_layer::lay(zones, vec![car], present, &HashMap::new(), &HashMap::new()).expect("the layer lays")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{EAST, Game, Input, NORTH, SOUTH, WEST, actors};

    const DIRECTIONS: [Cell; 4] = [NORTH, SOUTH, WEST, EAST];

    /// The margin the made zones of these tests stand in: a FireRed cell is found this far on.
    const BY: Cell = Cell(1, 1);

    fn present() -> World {
        World::load(&crate::game_data("world.json")).unwrap()
    }

    /// One press from `from`, and everything it starts run to its end (a jump, a slide, a way taken).
    fn go(world: &World, map: &str, from: Cell, d: Cell) -> Game {
        let mut game = Game::new(world, map);
        (game.position, game.previous) = (from, (map.to_owned(), from));
        game.update_elevation(world);
        (game.facing, game.continuous) = (d, true);
        game.tick(world, Input { direction: Some(d), run: false, interact: false });
        for _ in 0..1500 {
            game.tick(world, Input::default());
        }
        game
    }

    fn cells(m: &Map) -> impl Iterator<Item = Cell> + '_ {
        (0..m.height() as i32).flat_map(move |y| (0..m.width() as i32).map(move |x| Cell(x, y)))
    }

    #[test]
    fn wild_grass_stands_on_the_zone_s_tall_grass_cells() {
        let old = present();
        let made = laid(&old, &["route1"], BY);
        let (was, is) = (old.map("route1"), made.map("route1"));
        let grass: Vec<Cell> = cells(was).filter(|c| was.behavior(*c) == 0x02 && was.terrain_walkable(*c)).collect();
        assert!(!grass.is_empty());
        for c in grass {
            assert_eq!((is.behavior(c.offset(BY)), is.encounter_type(c.offset(BY))), (0x02, 1), "{c:?}");
        }
    }

    #[test]
    fn a_ledge_of_a_made_zone_is_jumped_one_way() {
        let old = present();
        let made = laid(&old, &["route1"], BY);
        let was = old.map("route1");
        let mut jumped = 0;
        for p in cells(was).filter(|p| was.behavior(*p) == 0x3b && was.walkable(p.offset(NORTH)) && was.walkable(p.offset(SOUTH))) {
            let (above, below) = (p.offset(NORTH).offset(BY), p.offset(SOUTH).offset(BY));
            assert_eq!(go(&made, "route1", above, SOUTH).position, below, "down over {p:?}");
            assert_eq!(go(&made, "route1", below, NORTH).position, below, "never up over {p:?}");
            jumped += 1;
        }
        assert!(jumped > 0);
    }

    #[test]
    fn surf_goes_on_and_off_at_a_bank_of_made_water_and_the_rod_is_cast_there() {
        let old = present();
        let made = laid(&old, &["pallet"], BY);
        let (was, is) = (old.map("pallet"), made.map("pallet"));
        let (shore, d) = cells(was).flat_map(|c| DIRECTIONS.map(|d| (c, d)))
            .find(|(c, d)| {
                let (w, back) = (c.offset(*d), c.offset(Cell(-d.0, -d.1)));
                was.terrain_walkable(*c) && !was.water(*c) && was.water(w) && was.walkable(back) && was.elevation(*c) == crate::surf::LAND
            })
            .expect("Pallet has a bank");
        let (shore, water) = (shore.offset(BY), shore.offset(d).offset(BY));
        assert!(is.water(water), "the zone's water");
        assert!(crate::fishing::can_fish(&made, "pallet", shore, d, crate::surf::LAND), "a bank to fish from");
        let mut game = Game::new(&made, "pallet");
        (game.position, game.facing, game.elevation) = (shore, d, crate::surf::LAND);
        assert_eq!(crate::surf::facing(&made, &game), Some(crate::surf::Ask::Surf));
        assert!(game.start_surf(&made, crate::surf::Surfer { species: 131, slot: crate::field_move::LENT_SLOT as u8, pid: 0 }));
        for _ in 0..200 {
            game.tick(&made, Input::default());
        }
        assert_eq!((game.position, game.surf.is_some()), (water, true));
        game.elevation = is.elevation(water);
        assert!(game.stop_surfing(&made, Cell(-d.0, -d.1)));
        for _ in 0..200 {
            game.tick(&made, Input::default());
        }
        assert_eq!((game.position, game.surf.is_some()), (shore, false));
    }

    #[test]
    fn a_warp_pad_on_a_made_zone_sends_him_to_its_partner() {
        let old = present();
        let made = laid(&old, &["saffron_gym"], BY);
        let was = old.map("saffron_gym");
        let mut taken = 0;
        for pad in was.warps.iter().filter(|w| w.map == "saffron_gym") {
            let Some(d) = DIRECTIONS.into_iter().find(|d| {
                let from = pad.at.offset(Cell(-d.0, -d.1));
                was.terrain_walkable(from) && !was.warps.iter().any(|w| w.at == from) && !was.npcs.iter().any(|n| n.at == from)
            }) else { continue };
            let from = pad.at.offset(Cell(-d.0, -d.1)).offset(BY);
            assert_eq!(go(&made, "saffron_gym", from, d).position, pad.to.offset(BY), "the pad at {:?}", pad.at);
            taken += 1;
        }
        assert!(taken > 0);
    }

    #[test]
    fn a_hole_of_the_mansion_s_third_floor_drops_him_on_a_made_zone() {
        let old = present();
        let floors = ["pokemon_mansion_1f", "pokemon_mansion_2f", "pokemon_mansion_3f"];
        let made = laid(&old, &floors, BY);
        let was = old.map("pokemon_mansion_3f");
        let mut fell = 0;
        for hole in was.warps.iter().filter(|w| was.behavior(w.at) == 0x66) {
            let Some(d) = DIRECTIONS.into_iter().find(|d| {
                let from = hole.at.offset(Cell(-d.0, -d.1));
                was.terrain_walkable(from) && !was.warps.iter().any(|w| w.at == from) && !was.npcs.iter().any(|n| n.at == from)
            }) else { continue };
            let after = go(&made, "pokemon_mansion_3f", hole.at.offset(Cell(-d.0, -d.1)).offset(BY), d);
            assert_eq!((after.map.as_str(), after.position), (hole.map.as_str(), hole.to.offset(BY)), "the hole at {:?}", hole.at);
            fell += 1;
        }
        assert!(fell > 0);
    }

    /// Every press from a cell beside a moving floor ends where it does on FireRed's own map: the spinner to its stop, the ice to its end.
    fn carried_as_firered(place: &str, floor: std::ops::RangeInclusive<u16>) {
        let old = present();
        let made = laid(&old, &[place], BY);
        let was = old.map(place);
        let plain = |c: Cell| was.terrain_walkable(c) && !floor.contains(&was.behavior(c)) && !was.warps.iter().any(|w| w.at == c) && !was.npcs.iter().any(|n| n.at == c);
        let mut carried = 0;
        for from in cells(was).filter(|c| plain(*c)) {
            for d in DIRECTIONS.into_iter().filter(|d| floor.contains(&was.behavior(from.offset(*d)))) {
                let before = go(&old, place, from, d);
                if before.map != place || before.position == from || before.position == from.offset(d) {
                    continue;
                }
                let after = go(&made, place, from.offset(BY), d);
                assert_eq!(after.position, before.position.offset(BY), "{place} from {from:?} going {d:?}");
                carried += 1;
            }
        }
        assert!(carried > 0, "{place}: no press was carried further than one step");
    }

    #[test]
    fn a_spinner_of_a_made_zone_carries_him_to_its_stop() {
        carried_as_firered("rocket_hideout_b2f", 0x54..=0x57);
    }

    #[test]
    fn ice_of_a_made_zone_carries_him_to_its_end() {
        carried_as_firered("icefall_cave_b1f", 0x23..=0x23);
    }

    fn laid_actors(made: &World) -> actors::Data {
        let mut data = actors::Data::source();
        made.laid.as_deref().expect("laid").lay_actors(&mut data);
        data
    }

    #[test]
    fn a_hidden_item_of_a_made_zone_answers_the_itemfinder_on_its_laid_cell() {
        use crate::itemfinder::{Response, search};
        let made = laid(&present(), &["viridian_forest"], BY);
        let h = actors::Data::source().maps["viridian_forest"].hidden.iter().find(|h| !h.underfoot).cloned().expect("the forest hides items");
        let data = laid_actors(&made);
        let found = search(&made, &data, "viridian_forest", h.at.offset(BY), &|f| f != h.flag);
        assert_eq!(found, Response::Near { dx: 0, dy: 0, dings: 4 });
    }

    #[test]
    fn a_picked_up_item_ball_is_gone_when_the_made_zone_is_entered_again() {
        let made = laid(&present(), &["viridian_forest"], BY);
        let ball = actors::Data::source().maps["viridian_forest"].objects.iter().find(|o| o.graphics == "OBJ_EVENT_GFX_ITEM_BALL" && o.flag != 0).cloned().expect("a ball");
        let data = laid_actors(&made);
        let mut state = crate::core::State::new(&crate::core::Data::source(), 1, 2);
        let there = |state: &crate::core::State| {
            let mut a = actors::Actors::default();
            a.load(&data, "viridian_forest", state, &[]).unwrap();
            a.actors.iter().any(|a| a.object.local_id == ball.local_id && a.present && a.at == ball.at.offset(BY))
        };
        assert!(there(&state), "on its laid cell");
        state.events.flag_set(ball.flag);
        assert!(!there(&state), "picked up: gone");
    }

    #[test]
    fn a_boulder_of_a_made_zone_is_pushed_and_stands_again_after_leaving() {
        let made = laid(&present(), &["safari_wardens_house"], BY);
        let mut game = Game::new(&made, "safari_wardens_house");
        let (him, boulder) = (Cell(12, 6).offset(BY), Cell(11, 6).offset(BY));
        (game.position, game.facing, game.strength) = (him, crate::WEST, true);
        game.tick(&made, Input { direction: Some(crate::WEST), run: false, interact: false });
        assert_eq!(game.pending_push, Some((boulder, crate::WEST)));
        let data = laid_actors(&made);
        let state = crate::core::State::new(&crate::core::Data::source(), 1, 2);
        let mut room = actors::Actors::default();
        room.load(&data, "safari_wardens_house", &state, &[]).unwrap();
        let i = room.actors.iter().position(|a| a.at == boulder).expect("the boulder on its laid cell");
        room.actors[i].at = boulder.offset(crate::WEST);
        room.load(&data, "safari_wardens_house", &state, &[]).unwrap();
        assert!(room.actors.iter().any(|a| a.at == boulder), "back on its cell");
    }

    #[test]
    fn a_made_up_zone_s_water_grass_and_hole_are_its_own() {
        let world = yard(&present());
        let is = world.map("yard");
        for x in [6, 7] {
            assert_eq!((is.behavior(Cell(x, 1)), is.encounter_type(Cell(x, 1))), (0x02, 1), "tall grass at {x}");
        }
        let (shore, water, land) = (Cell(4, 7), Cell(5, 7), crate::surf::LAND);
        assert!(is.water(water), "the zone's water");
        assert!(crate::fishing::can_fish(&world, "yard", shore, EAST, land), "a bank to fish from");
        let mut game = Game::new(&world, "yard");
        (game.position, game.facing, game.elevation) = (shore, EAST, land);
        assert_eq!(crate::surf::facing(&world, &game), Some(crate::surf::Ask::Surf));
        assert!(game.start_surf(&world, crate::surf::Surfer { species: 131, slot: crate::field_move::LENT_SLOT as u8, pid: 0 }));
        for _ in 0..200 {
            game.tick(&world, Input::default());
        }
        assert_eq!((game.position, game.surf.is_some()), (water, true));
        game.elevation = is.elevation(water);
        assert!(game.stop_surfing(&world, WEST));
        for _ in 0..200 {
            game.tick(&world, Input::default());
        }
        assert_eq!((game.position, game.surf.is_some()), (shore, false));
        let fallen = go(&world, "silph_co_elevator", Cell(1, 2), NORTH);
        assert_eq!((fallen.map.as_str(), fallen.position), ("yard", Cell(4, 1)), "down the hole");
    }

    #[test]
    fn a_made_up_zone_s_ledge_spinner_ice_pads_and_lift_are_its_own() {
        let world = yard(&present());
        assert_eq!(go(&world, "yard", Cell(1, 0), SOUTH).position, Cell(1, 2), "down over the ledge");
        assert_eq!(go(&world, "yard", Cell(1, 2), NORTH).position, Cell(1, 2), "never up over it");
        assert_eq!(go(&world, "yard", Cell(2, 3), SOUTH).position, Cell(5, 4), "the spinner carries him to its stop");
        assert_eq!(go(&world, "yard", Cell(1, 6), EAST).position, Cell(6, 6), "the ice carries him past its end");
        assert_eq!(go(&world, "yard", Cell(0, 8), EAST).position, Cell(7, 8), "a pad sends him to its partner");
        let mut game = go(&world, "yard", Cell(8, 2), SOUTH);
        assert_eq!((game.map.as_str(), game.position), ("silph_co_elevator", Cell(4, 3)), "into the car, on its mat");
        assert_eq!(world.map("silph_co_elevator").dynamic_warps, vec![Cell(4, 3)], "the car's door is kept, on the zone's cell");
        game.dynamic_warp = Some(("yard".into(), Cell(8, 5)));
        // Off the mat and back onto it (a press to a new side may only turn him).
        for d in [NORTH, NORTH, SOUTH, SOUTH] {
            game.tick(&world, Input { direction: Some(d), run: false, interact: false });
            for _ in 0..200 {
                game.tick(&world, Input::default());
            }
        }
        assert_eq!((game.map.as_str(), game.position), ("yard", Cell(8, 5)), "out where the ride says");
    }
}


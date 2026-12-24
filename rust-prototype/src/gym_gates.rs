//! The quiz gates of the Cinnabar Gym (BLAINE's quiz): panels FireRed's map.bin has shut, that each quiz script opens
//! with `setmetatile` (CinnabarIsland_Gym_EventScript_OpenDoor1 to 6: a quiz answered right, or its trainer beaten, and the map's OnLoad
//! for each flag set). The three cells of BLAINE's door frame (row 20) are set by no script and stay shut. What is on show is read from the map's cells now, never from a second copy of the quiz's state: a gate cell (the
//! room's kind `gate`, named by its shipped metatile) that FireRed blocks now is a shut panel; once the script has set the cell open it is
//! floor. The room builder lays a gate cell as floor (`crate::furniture_plan::plan`: the kind is no piece and no wall); `presentation.rs` draws the panel.
use crate::cell_kinds::{cell_kind, CellKind};
use crate::{Cell, Map};

/// The map the gates belong to.
pub const MAP: &str = "cinnabar_gym";

/// Whether `at` is a gate cell this module draws: the Cinnabar Gym's own cells of the room's kind `gate` (shut or opened), no other map's.
pub fn draws(map: &Map, at: Cell) -> bool {
    map.id == MAP && matches!(cell_kind(map, at), CellKind::Kind(ref k) if k == "gate")
}

/// The gate cells the map shows shut now: a cell of the room's kind `gate` that FireRed's collision blocks and whose metatile is still a gate's (a
/// script that sets a retracted barrier there leaves no panel), row by row.
pub fn shut(map: &Map) -> Vec<Cell> {
    if map.id != MAP {
        return Vec::new();
    }
    let mut out = Vec::new();
    for z in 0..map.height() as i32 {
        for x in 0..map.width() as i32 {
            let c = Cell(x, z);
            if draws(map, c) && !map.terrain_walkable(c) && crate::cell_kinds::kind_now(map, c).as_deref() == Some("gate") {
                out.push(c);
            }
        }
    }
    out
}

/// rooms-shut-doors: the cells of a room that FireRed ships walkable and a script has shut since (`setmetatile`, impassable): the Silph Co. doors until
/// the CARD KEY, the League's doors behind the player. The room's plan reads the map as shipped, so nothing else is drawn there: `presentation.rs` draws
/// a shut door panel. The quiz gates above and the Vermilion beams are drawn by their own rules.
pub fn script_shut(map: &Map) -> Vec<Cell> {
    if map.id == MAP || !map.indoor || crate::furniture_plan::room(map).is_none() {
        return Vec::new();
    }
    let cells = (0..map.height() as i32).flat_map(|z| (0..map.width() as i32).map(move |x| Cell(x, z)));
    cells.filter(|&c| map.shipped_walkable(c) && !map.terrain_walkable(c)).collect()
}

/// The shut cells as doors: each connected block is one, (west, north, east, south) and whether it stands across x (it bars the way north and south)
/// rather than across z.
pub fn shut_doors(map: &Map) -> Vec<([i32; 4], bool)> {
    let mut left = script_shut(map);
    let mut out = Vec::new();
    while let Some(first) = left.pop() {
        let mut block = vec![first];
        let mut k = 0;
        while k < block.len() {
            let c = block[k];
            let (near, far): (Vec<Cell>, Vec<Cell>) = left.iter().partition(|d| (d.0 - c.0).abs() + (d.1 - c.1).abs() == 1);
            block.extend(near);
            left = far;
            k += 1;
        }
        let [w, n, e, s] = [block.iter().map(|c| c.0).min(), block.iter().map(|c| c.1).min(), block.iter().map(|c| c.0).max(), block.iter().map(|c| c.1).max()].map(Option::unwrap_or_default);
        let open = |x: i32, z: i32| usize::from(map.terrain_walkable(Cell(x, z)));
        let ns: usize = (w..=e).map(|x| open(x, n - 1) + open(x, s + 1)).sum();
        let we: usize = (n..=s).map(|z| open(w - 1, z) + open(e + 1, z)).sum();
        out.push(([w, n, e, s], ns >= we));
    }
    out
}

/// rooms-shut-doors: `plan` without what stood on cells FireRed ships shut and a switch has opened since (the Mansion's shutters and their shelves,
/// the walls beside them): the plan reads the map as shipped, so they stayed drawn and were walked through. Stairs stay.
pub fn as_opened(map: &Map, plan: &crate::furniture_plan::Plan) -> crate::furniture_plan::Plan {
    let opened = |c: Cell| map.in_bounds(c) && !map.shipped_walkable(c) && map.terrain_walkable(c);
    let mut out = plan.clone();
    out.pieces.retain(|p| p.stairs.is_some() || p.cells.is_empty() || !p.cells.iter().all(|&c| opened(c)));
    out.walls.retain(|b| {
        let [x, z] = b.rect.centre();
        !opened(Cell(x.round() as i32, z.round() as i32))
    });
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The Pokemon Mansion's switch opens shutters that ship shut: nothing of the plan stays drawn on the cells it opens.
    #[test]
    fn nothing_stays_drawn_where_a_switch_has_opened() {
        let world = crate::World::load(&crate::game_data("world.json")).unwrap();
        let mut map = world.map("pokemon_mansion_1f").clone();
        let plan = crate::furniture_plan::plan(&map);
        let over = |p: &crate::furniture_plan::Plan, c: Cell| {
            p.pieces.iter().any(|q| q.cells.contains(&c)) || p.walls.iter().any(|b| b.rect.covers(c) > 0.5)
        };
        let cells: Vec<Cell> = (22..=24).flat_map(|x| [Cell(x, 10), Cell(x, 11)]).collect();
        assert!(cells.iter().all(|&c| over(&as_opened(&map, &plan), c)), "shut as shipped");
        for &c in &cells {
            map.set_metatile(c, 0x281, false);
        }
        let now = as_opened(&map, &plan);
        assert!(cells.iter().all(|&c| !over(&now, c)), "the shutter and its shelf are gone");
    }

    /// A Silph Co. door the map's own OnLoad shuts (no CARD KEY yet) is a cell the game must draw: the floor was walked and nothing showed there.
    #[test]
    fn a_door_a_script_shut_is_drawn_until_it_is_opened() {
        use crate::field::{Data as FieldData, Host, Step, Vm};
        let world = crate::World::load(&crate::game_data("world.json")).unwrap();
        let mut map = world.map("silph_co_2f").clone();
        assert!(script_shut(&map).is_empty(), "as shipped nothing is shut");
        let (field, core) = (FieldData::source(), crate::core::Data::source());
        let mut state = crate::core::State::new(&core, 1, 2);
        let mut vm = Vm::start(&field, "SilphCo_2F_OnLoad").unwrap();
        for _ in 0..256 {
            match vm.run(&field, &core, &mut state, 64).unwrap() {
                Step::End => break,
                Step::Host(Host::SetMetatile { x, y, metatile, impassable }) => map.set_metatile(Cell(i32::from(x), i32::from(y)), metatile, impassable),
                _ => {}
            }
        }
        let shut = script_shut(&map);
        assert!(shut.contains(&Cell(5, 9)) && shut.contains(&Cell(6, 9)), "door 1 is shut and drawn: {shut:?}");
        let doors = shut_doors(&map);
        assert!(doors.contains(&([5, 8, 6, 9], true)) && doors.len() == 2, "two doors, each across the way north: {doors:?}");
    }

    /// At entry every gate is shut: the 16 gate cells of the map, exactly (each quiz's two cells in a row of the wall, BLAINE's door
    /// frame in row 20, and the three cells of the way to BLAINE). Each quiz script (OpenDoor1 to 6, run through the field's script engine) takes its gate's cells
    /// out and no other.
    #[test]
    fn a_gate_is_drawn_while_it_is_shut_and_is_floor_once_opened() {
        let world = crate::World::load(&crate::game_data("world.json")).unwrap();
        let map = world.map(MAP).clone();
        let key = |c: &Cell| (c.1, c.0);
        let mut shut_now = shut(&map);
        shut_now.sort_by_key(key);
        let mut expected: Vec<Cell> = [(5, 9), (6, 9), (17, 9), (18, 9), (26, 9), (27, 9), (17, 16), (18, 16), (5, 17), (6, 17), (10, 20), (11, 20), (12, 20), (11, 21), (11, 22), (11, 23)]
            .iter()
            .map(|(x, z)| Cell(*x, *z))
            .collect();
        expected.sort_by_key(key);
        assert_eq!(shut_now, expected, "the gates shut at entry");
        // Each OpenDoorN of the decomp, run through the field's own script engine on a fresh gym; every setmetatile it makes is applied to the map.
        // The cells that leave `shut` are exactly the gate cells the script opens (scripts.inc: door 1 (26..27,9), 2 (17..18,9), 3 (17..18,16),
        // 4 (11,21..23) (11,21 becomes the retracted barrier 0x2D1, impassable but no gate metatile, so no panel), 5 (5..6,17), 6 (5..6,9)).
        use crate::field::{Data as FieldData, Host, Step, Vm};
        let (field, core) = (FieldData::source(), crate::core::Data::source());
        let mut state = crate::core::State::new(&core, 1, 2);
        let opens: [&[(i32, i32)]; 6] = [&[(26, 9), (27, 9)], &[(17, 9), (18, 9)], &[(17, 16), (18, 16)], &[(11, 21), (11, 22), (11, 23)], &[(5, 17), (6, 17)], &[(5, 9), (6, 9)]];
        for (n, open) in opens.iter().enumerate() {
            let label = format!("CinnabarIsland_Gym_EventScript_OpenDoor{}", n + 1);
            let mut gym = world.map(MAP).clone();
            let mut vm = Vm::start(&field, &label).unwrap_or_else(|e| panic!("{label}: {e}"));
            let mut ended = false;
            for _ in 0..64 {
                match vm.run(&field, &core, &mut state, 64).unwrap_or_else(|e| panic!("{label}: {e}")) {
                    Step::End => {
                        ended = true;
                        break;
                    }
                    Step::Budget => {}
                    Step::Host(Host::SetMetatile { x, y, metatile, impassable }) => gym.set_metatile(Cell(i32::from(x), i32::from(y)), metatile, impassable),
                    Step::Host(h) => panic!("{label}: {h:?}"),
                }
            }
            assert!(ended, "{label}: the script did not reach its end");
            let mut want: Vec<Cell> = expected.iter().copied().filter(|c| !open.contains(&(c.0, c.1))).collect();
            want.sort_by_key(key);
            let mut got = shut(&gym);
            got.sort_by_key(key);
            assert_eq!(got, want, "{label}: its gate's cells leave and no other gate does (BLAINE's door frame (10..12,20) stays shut)");
        }
    }
}

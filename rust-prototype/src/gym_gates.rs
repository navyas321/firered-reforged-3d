//! The quiz gates of the Cinnabar Gym (BLAINE's quiz): panels FireRed's map.bin has shut, that each quiz script opens
//! with `setmetatile` (CinnabarIsland_Gym_EventScript_OpenDoor1 to 6: a quiz answered right, or its trainer beaten, and the map's OnLoad
//! for each flag set). The three cells of BLAINE's door frame (row 20) are set by no script and stay shut. What is on show is read from the map's cells now, never from a second copy of the quiz's state: a gate cell (the
//! room's kind `gate`, named by its shipped metatile) that FireRed blocks now is a shut panel; once the script has set the cell open it is
//! floor. The room builder lays a gate cell as floor (`rooms::plan`: the kind is no piece and no wall); `presentation.rs` draws the panel.
use crate::rooms::{cell_kind, CellKind};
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
            if draws(map, c) && !map.terrain_walkable(c) && crate::rooms::kind_now(map, c).as_deref() == Some("gate") {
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
    if map.id == MAP || !map.indoor || crate::rooms::room(map).is_none() {
        return Vec::new();
    }
    let cells = (0..map.height() as i32).flat_map(|z| (0..map.width() as i32).map(move |x| Cell(x, z)));
    cells.filter(|&c| map.shipped_walkable(c) && !map.terrain_walkable(c)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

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

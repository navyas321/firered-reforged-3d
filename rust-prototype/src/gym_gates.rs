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

#[cfg(test)]
mod tests {
    use super::*;

    /// At entry every gate is shut: the 16 gate cells of the map, exactly (each quiz's two cells in a row of the wall, BLAINE's door
    /// frame in row 20, and the three cells of the way to BLAINE). A script that opens a gate (the cell set open, as OpenDoor1 sets (26, 9) and (27, 9)) takes its cells
    /// out and no other.
    #[test]
    fn a_gate_is_drawn_while_it_is_shut_and_is_floor_once_opened() {
        let world = crate::World::load(&crate::game_data("world.json")).unwrap();
        let mut map = world.map(MAP).clone();
        let key = |c: &Cell| (c.1, c.0);
        let mut shut_now = shut(&map);
        shut_now.sort_by_key(key);
        let mut expected: Vec<Cell> = [(5, 9), (6, 9), (17, 9), (18, 9), (26, 9), (27, 9), (17, 16), (18, 16), (5, 17), (6, 17), (10, 20), (11, 20), (12, 20), (11, 21), (11, 22), (11, 23)]
            .iter()
            .map(|(x, z)| Cell(*x, *z))
            .collect();
        expected.sort_by_key(key);
        assert_eq!(shut_now, expected, "the gates shut at entry");
        // OpenDoor1: METATILE_CinnabarGym_Floor_WallLeftEdge 0x2CF and _WallRightEdge 0x2CE, passable.
        map.set_metatile(Cell(26, 9), 0x2CF, false);
        map.set_metatile(Cell(27, 9), 0x2CE, false);
        let mut after = shut(&map);
        after.sort_by_key(key);
        expected.retain(|c| *c != Cell(26, 9) && *c != Cell(27, 9));
        assert_eq!(after, expected, "the opened gate's cells are floor and every other gate stays shut");
        // OpenDoor4 (scripts.inc:686): (11,21) becomes METATILE_CinnabarGym_Wall_RetractedBarrier 0x2D1 and is still impassable (collision 1),
        // but 0x2D1 is no gate metatile, so no panel is drawn on it; (11,22) is Floor_ShadeFull 0x289 and (11,23) Floor 0x281. The three
        // cells of BLAINE's door frame in row 20 are set by no script and stay shut for good.
        map.set_metatile(Cell(11, 21), 0x2D1, true);
        map.set_metatile(Cell(11, 22), 0x289, false);
        map.set_metatile(Cell(11, 23), 0x281, false);
        let mut after4 = shut(&map);
        after4.sort_by_key(key);
        expected.retain(|c| c.0 != 11 || c.1 < 21);
        assert_eq!(after4, expected, "OpenDoor4 takes the way to BLAINE's three cells out; the frame in row 20 stays");
        assert!(expected.contains(&Cell(10, 20)) && expected.contains(&Cell(11, 20)) && expected.contains(&Cell(12, 20)));
    }
}

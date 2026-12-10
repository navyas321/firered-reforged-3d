//! The one rule for a way into a building from outdoors (BL-3282, BL-3283): the door's face stands on the edge of its warp
//! cell, stepping onto a warp cell warps, and no cell behind a door's face is walkable. FireRed's own doorway art is
//! sometimes wider than its warps (Route 2's gates draw a doorway four cells wide with a warp on the middle two), so a
//! walkable cell of that doorway beside a warp could be stood on, past the drawn door, without warping: the rule gives
//! it the warp of its neighbour (`complete_door_warps`, marked `LANE` as a stairs' landing cells are, BL-3256).
//! Pure rules over a map's cells; world_fill.rs draws the doors and the building behind them from the same functions.
use crate::{Cell, Map, Warp, LANE};

/// FireRed's arrow warps (MB_EAST/WEST/NORTH/SOUTH_ARROW_WARP, metatile_behaviors.h): the way one walks onto them.
pub const ARROWS: [(u16, Cell); 4] = [(0x62, Cell(1, 0)), (0x63, Cell(-1, 0)), (0x64, Cell(0, -1)), (0x65, Cell(0, 1))];
/// FireRed's door (MB_WARP_DOOR), walked into northward (lib.rs collision).
pub const MB_WARP_DOOR: u16 = 0x69;
/// A doorway's walkable cells beside a warp, up to this many each side, are part of the doorway.
pub const ALCOVE: usize = 2;

/// The map's letter for a cell (`X` blocked, `W` water, `.` open, ...); `X` outside the map.
pub fn tile(m: &Map, x: i32, z: i32) -> u8 {
    if x < 0 || z < 0 || x >= m.width() as i32 || z >= m.height() as i32 {
        return b'X';
    }
    m.tiles[z as usize].as_bytes()[x as usize]
}

/// The way the player walks into a warp's tile: an arrow warp's own; north for FireRed's door; for another blocked
/// entry tile, from its open side (south first, as a door is); for an open one, towards the building beside it
/// (north first). None when the rule finds no way in.
pub fn way_in(m: &Map, at: Cell) -> Option<Cell> {
    let Cell(x, z) = at;
    let open = |x: i32, z: i32| x >= 0 && z >= 0 && x < m.width() as i32 && z < m.height() as i32 && !matches!(tile(m, x, z), b'X' | b'W');
    let b = m.behavior(at);
    if let Some((_, d)) = ARROWS.iter().find(|(k, _)| *k == b) {
        Some(*d)
    } else if b == MB_WARP_DOOR {
        Some(Cell(0, -1))
    } else if tile(m, x, z) == b'X' {
        [Cell(0, 1), Cell(0, -1), Cell(-1, 0), Cell(1, 0)].into_iter().find(|d| open(x + d.0, z + d.1)).map(|d| Cell(-d.0, -d.1))
    } else {
        [Cell(0, -1), Cell(0, 1), Cell(-1, 0), Cell(1, 0)].into_iter().find(|d| m.in_bounds(Cell(x + d.0, z + d.1)) && tile(m, x + d.0, z + d.1) == b'X')
    }
}

/// The way into the warp at `at`: `way_in`, except that a cell the game gave its neighbour's warp (`LANE`) is walked into the
/// way that neighbour is (the nearest warp of the same place that is FireRed's own).
pub fn way_of(m: &Map, at: Cell) -> Option<Cell> {
    let lane = m.warps.iter().find(|w| w.at == at && w.source_index == LANE);
    let base = lane.and_then(|l| {
        m.warps.iter().filter(|w| w.source_index != LANE && w.map == l.map && w.to == l.to).min_by_key(|w| (w.at.0 - at.0).abs() + (w.at.1 - at.1).abs())
    });
    way_in(m, base.map_or(at, |w| w.at))
}

/// The walkable cells of a doorway beside a warp that are no warp themselves: from each warp into a building, along
/// the face each way, the walkable cells up to `ALCOVE` of them, ended by a cell one cannot walk on (or by another
/// warp), each entered from the open side and with the building behind it. Each: (cell, the warp it joins).
pub fn doorway_cells(m: &Map, indoor: &dyn Fn(&str) -> bool) -> Vec<(Cell, usize)> {
    let is_warp = |c: Cell| m.warps.iter().any(|w| w.at == c);
    let mut out: Vec<(Cell, usize)> = Vec::new();
    for (i, w) in m.warps.iter().enumerate().filter(|(_, w)| w.source_index != LANE && indoor(&w.map)) {
        let Some(d) = way_in(m, w.at) else { continue };
        let side = Cell(d.1.abs(), d.0.abs());
        for s in [1, -1] {
            let step = Cell(side.0 * s, side.1 * s);
            let (mut run, mut c, mut closed) = (Vec::new(), w.at.offset(step), false);
            while m.in_bounds(c) {
                if is_warp(c) || !m.terrain_walkable(c) {
                    closed = true;
                    break;
                }
                run.push(c);
                if run.len() > ALCOVE {
                    break;
                }
                c = c.offset(step);
            }
            let taken = |c: &Cell| m.npcs.iter().any(|n| n.claims(*c)) || m.signs.iter().any(|v| v.at == *c) || out.iter().any(|o| o.0 == *c);
            let behind_open = |c: &Cell| m.terrain_walkable(c.offset(d));
            let from_open = |c: &Cell| m.terrain_walkable(Cell(c.0 - d.0, c.1 - d.1));
            if closed && !run.is_empty() && run.iter().all(|c| from_open(c) && !behind_open(c) && !taken(c)) {
                out.extend(run.into_iter().map(|c| (c, i)));
            }
        }
    }
    out
}

/// BL-3282: every walkable cell of a doorway beside a warp gets the warp of its neighbour, so no cell behind a door's face
/// can be stood on without going in. Called once the world's maps are all read (`World::load`).
pub fn complete_door_warps(maps: &mut [Map]) {
    let indoor: std::collections::HashSet<String> = maps.iter().filter(|m| m.indoor).map(|m| m.id.clone()).collect();
    for m in maps.iter_mut().filter(|m| !m.indoor) {
        let add: Vec<Warp> = doorway_cells(m, &|id| indoor.contains(id))
            .into_iter()
            .map(|(at, i)| Warp { at, map: m.warps[i].map.clone(), to: m.warps[i].to, source_index: LANE, to_indoor: m.warps[i].to_indoor })
            .collect();
        m.warps.extend(add);
    }
}

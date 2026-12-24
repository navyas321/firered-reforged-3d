//! The lanes a stairs' cells make (D-1024).

use crate::{Cell, Map, Warp, LANE};
use std::collections::{HashMap, HashSet};
use std::sync::OnceLock;
use crate::floor_geom::{Rect, Side};
use crate::cell_kinds::*;
use crate::open_sky::*;
use crate::furniture_plan::*;

/// BL-3256: the rule for every stairs and escalator a built room draws: each cell of the way on and off it warps. FireRed
/// gives one cell of the landing a warp (Red's room: (10, 2) of a landing two cells wide), but the piece is drawn across its
/// whole width, so a cell beside the warp looked like the stairs and could be stood on without going down. Every open
/// cell on the entry side of the piece, across its width, becomes a warp to the same place (marked `LANE`) except a cell another map's
/// warp arrives at or the floor below a down-left stairs landing (`World::landing_floor`, D-1024), (its marker is its neighbour's, so it is drawn and counted as the same way through),
/// and except a cell that is an arrival cell's way off (`keeps_arrival_way_off`, BUG-9267638e).
pub fn complete_stair_warps(map: &mut Map, arrivals: Option<&HashSet<Cell>>) {
    if !map.indoor || room(map).is_none() {
        return;
    }
    let plan = plan(map);
    if !plan.complete() {
        return;
    }
    let mut add: Vec<(Cell, Cell, String)> = Vec::new();
    for piece in plan.pieces.iter().filter(|p| p.stairs.is_some()) {
        let Some((_, entry)) = piece.stairs else { continue };
        let mut lane: Vec<Cell> = Vec::new();
        for c in piece.cells.iter().map(|c| c.offset(entry.step())) {
            if !piece.cells.contains(&c) && !lane.contains(&c) {
                lane.push(c);
            }
        }
        let Some(base) = lane.iter().find_map(|c| map.warps.iter().find(|w| w.at == *c)) else { continue };
        let (to, dest) = (base.to, base.map.clone());
        for c in lane {
            let taken = map.warps.iter().any(|w| w.at == c)
                || add.iter().any(|a| a.0 == c)
                || map.signs.iter().any(|s| s.at == c)
                || map.npcs.iter().any(|n| n.at == c)
                || plan.pieces.iter().any(|q| !q.stand && q.cells.contains(&c));
            // D-1024: a cell another map's warp arrives at is where the player stands on coming up the stairs: plain floor, not the lane.
            let arrives = arrivals.is_some_and(|a| a.contains(&c));
            if !taken && !arrives && map.in_bounds(c) && map.shipped_walkable(c) {
                add.push((c, to, dest.clone()));
            }
        }
    }
    // BUG-9267638e: a lane never takes an arrival cell's last way off.
    let lanes: Vec<Cell> = add.iter().map(|a| a.0).collect();
    let m: &Map = map;
    add.retain(|a| !keeps_arrival_way_off(m, arrivals, &lanes, a.0));
    for (at, to, dest) in add {
        map.warps.push(Warp { at, map: dest, to, source_index: LANE, to_indoor: None }); // `World::load` sets it for every warp after
    }
}

/// BUG-9267638e: the cells beside `at` that a step lands on as floor. Such a cell is open as the map shipped, no warp is taken
/// there (`Map::warp_taken_at`), and it is not one of `lanes`, the cells about to get a lane warp.
pub fn floor_beside(map: &Map, at: Cell, lanes: &[Cell]) -> Vec<Cell> {
    [Cell(0, -1), Cell(0, 1), Cell(-1, 0), Cell(1, 0)]
        .into_iter()
        .map(|d| at.offset(d))
        .filter(|c| map.shipped_walkable(*c) && map.warp_taken_at(*c).is_none() && !lanes.contains(c))
        .collect()
}

/// BUG-9267638e: whether the lane cell `c` stays plain floor. It does when it is beside a cell another map's warp arrives at
/// (`World::arrival_cells`), and that cell would have no floor to step onto (`floor_beside`) if the cells of `lanes` were lane warps.
///
/// FireRed lands the player who comes down from the captain's office on the S.S. Anne 2F corridor's stairs warp, (30, 2)
/// (SSAnne_2F_Corridor map.json warp 2, MB_UP_RIGHT_STAIR_WARP). He walks off south onto (30, 3), plain floor (MB_NORMAL, no
/// warp event); walls close the stairs' other three sides. A directional stairs warps only for the key pressed towards it
/// (field_control_avatar.c 825-854, 924-942), so (30, 3) is no way back up. The game draws the stairs two cells tall
/// (31..32, 2..3), so the lane rule made (30, 3) a warp to the office. Every step off the arrival then went straight back up,
/// and the player could not leave the ship. D-1024 keeps the arrival cell itself floor; this keeps its way off floor too.
///
/// The same rule holds on three other floors:
/// - Pokemon Tower 2F (4, 10), coming down from 3F: (4, 9) and (4, 11).
/// - Pokemon Tower 5F (18, 10), coming down from 6F: (18, 9) and (18, 11).
/// - The Celadon Condominiums' 2F and 3F, whose stairs warps stand side by side: (11, 3), (12, 3) and (12, 3).
///
/// FireRed has plain floor on each of those cells.
pub fn keeps_arrival_way_off(map: &Map, arrivals: Option<&HashSet<Cell>>, lanes: &[Cell], c: Cell) -> bool {
    arrivals.is_some_and(|a| a.iter().any(|x| (x.0 - c.0).abs() + (x.1 - c.1).abs() == 1 && floor_beside(map, *x, lanes).is_empty()))
}

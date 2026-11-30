//! What fills a blocked cell that nothing drawn shows (BL-3101; design WORLD-reads-as-it-plays WR-2, WR-3), and
//! where a ledge's lip runs (BL-3102, WR-5, WR-6). Pure rules over a map's cells, for any outdoor map: one drawn
//! from Let's Go's own area model (the area's cover comes from the import), one dressed with kit pieces on Let's
//! Go's ground (Route 1), or one dressed with kit pieces alone (`kit_pass`, no area). presentation.rs draws what
//! these say; tools/world_gaps_report.py follows the same rules.
use bevy::math::Vec2;
use firered_native_prototype::{Cell, Map};

/// FireRed's tree metatiles (presentation.rs draws a tree on the even cell of each 2x2 block of them).
pub const TREE_TILES: [u16; 18] = [0x0e, 0x0f, 0x1c, 0x1d, 0x1e, 0x1f, 0x14, 0x15, 0x16, 0x17, 0x24, 0x25, 0x26, 0x27, 0x2aa, 0x2ab, 0x2b2, 0x2ba];
/// A kit tree is not drawn this near a Let's Go tree (tiles): the Let's Go tree stands there.
pub const LG_TREE_NEAR: f32 = 1.6;
/// A blocked cell is shown when at least this much of it is covered (WR-2).
pub const SHOWN: f32 = 0.5;

/// What fills a blocked cell (WR-3): the kind of thing that blocks it in FireRed.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Filler {
    /// Undergrowth joined to its row: Let's Go's small tree, under and between the trees, for a tree cell and for
    /// any other blocked cell nothing of its own reaches (a building's side, a wall end).
    Bush,
    /// A section of the place's own fence, along the row or the column the fence runs in.
    Fence { along_x: bool },
    /// The place's signpost.
    Sign,
}

fn tile(m: &Map, x: i32, z: i32) -> u8 {
    if x < 0 || z < 0 || x >= m.width() as i32 || z >= m.height() as i32 {
        return b'X';
    }
    m.tiles[z as usize].as_bytes()[x as usize]
}

fn metatile(m: &Map, x: i32, z: i32) -> u16 {
    m.cell(Cell(x, z)) & 0x3ff
}

fn prop_at<'a>(m: &'a Map, x: i32, z: i32, kinds: &[&str]) -> Option<&'a firered_native_prototype::Prop> {
    m.props.iter().find(|v| kinds.contains(&v.kind.as_str()) && x >= v.at.0 && x < v.at.0 + v.size.0 && z >= v.at.1 && z < v.at.1 + v.size.1)
}

/// Where the kit tree of the 2x2 tree block anchored at (x, z) (its even cell) stands, if one does: the anchor
/// must be a tree tile no house, lab or sign covers. In the middle of the block; with `centred` (a map on Let's Go
/// ground), in the middle of the block's blocked tree cells, so a tree never stands over FireRed's walkable tree
/// tops (WR-4), and none when the block has no blocked tree cell.
pub fn tree_spot(m: &Map, x: i32, z: i32, centred: bool) -> Option<(f32, f32)> {
    if x.rem_euclid(2) != 0 || z.rem_euclid(2) != 0 || !TREE_TILES.contains(&metatile(m, x, z)) || prop_at(m, x, z, &["house", "lab", "sign"]).is_some() {
        return None;
    }
    if !centred {
        return Some((x as f32 + 0.5, z as f32 + 0.5));
    }
    let cells: Vec<(i32, i32)> = [(x, z), (x + 1, z), (x, z + 1), (x + 1, z + 1)]
        .into_iter()
        .filter(|&(cx, cz)| tile(m, cx, cz) == b'X' && cx < m.width() as i32 && cz < m.height() as i32 && TREE_TILES.contains(&metatile(m, cx, cz)))
        .collect();
    if cells.is_empty() {
        return None;
    }
    let n = cells.len() as f32;
    Some((cells.iter().map(|c| c.0 as f32).sum::<f32>() / n, cells.iter().map(|c| c.1 as f32).sum::<f32>() / n))
}

/// Whether the kit pieces presentation.rs places from FireRed's cells (`spawn_map_blocks`) cover a blocked cell:
/// a house, lab or sign over it; a tree drawn for its 2x2 block (`tree_spot`, not where a Let's Go tree stands); a
/// stone or a fence on any other blocked cell.
pub fn kit_covers(m: &Map, x: i32, z: i32, lg_trees: &[Vec2], centred: bool) -> bool {
    if prop_at(m, x, z, &["house", "lab", "sign"]).is_some() {
        return true;
    }
    if TREE_TILES.contains(&metatile(m, x, z)) {
        let (ax, az) = (x - x.rem_euclid(2), z - z.rem_euclid(2));
        return tree_spot(m, ax, az, centred).is_some_and(|(tx, tz)| !lg_trees.iter().any(|t| t.distance(Vec2::new(tx, tz)) < LG_TREE_NEAR));
    }
    true
}

/// The blocked cells that nothing drawn shows, and what fills each. `cover(x, z)`: how much of the cell the
/// area's model covers (0 without one); `kit_pass`: whether the kit pieces are placed from the cells on this map;
/// `lg_trees`: the Let's Go trees kept on it; `centred`: the map stands on Let's Go's ground (`tree_spot`).
pub fn fillers(m: &Map, cover: &dyn Fn(i32, i32) -> f32, kit_pass: bool, lg_trees: &[Vec2], centred: bool) -> Vec<(Cell, Filler)> {
    let mut out = Vec::new();
    for z in 0..m.height() as i32 {
        for x in 0..m.width() as i32 {
            if tile(m, x, z) != b'X' {
                continue;
            }
            if kit_pass && kit_covers(m, x, z, lg_trees, centred) {
                continue;
            }
            if cover(x, z) >= SHOWN {
                continue;
            }
            let mid = metatile(m, x, z);
            let kind = if m.signs.iter().any(|s| s.at == Cell(x, z)) || prop_at(m, x, z, &["sign"]).is_some() {
                Filler::Sign
            } else if super::scenery_fit::FENCES.contains(&mid) {
                let fence = |x, z| tile(m, x, z) == b'X' && super::scenery_fit::FENCES.contains(&metatile(m, x, z));
                Filler::Fence { along_x: fence(x - 1, z) || fence(x + 1, z) || !(fence(x, z - 1) || fence(x, z + 1)) }
            } else {
                Filler::Bush
            };
            out.push((Cell(x, z), kind));
        }
    }
    out
}

/// How far a bush filler reaches from its centre at full size (Let's Go's small tree at 0.6 is about 1.3 tiles
/// across, with its size jitter up to 1.08).
pub const BUSH_REACH: f32 = 0.7;

/// Where a bush filler for `cell` stands and how big (1 is full size), so that it stays clear of every building's
/// drawn box (x0, x1, z0, z1; M1: no undergrowth inside a building). It moves away from a box it would reach into, by
/// up to 0.45 of a tile, and is made smaller when that is not enough.
pub fn bush_spot(cell: Cell, boxes: &[[f32; 4]]) -> (f32, f32, f32) {
    let (mut x, mut z) = (cell.0 as f32, cell.1 as f32);
    const SHIFT: f32 = 0.45;
    for b in boxes {
        let [x0, x1, z0, z1] = *b;
        // The box beside the cell along one axis (the cell's centre is outside the box).
        let over_z = z > z0 - BUSH_REACH && z < z1 + BUSH_REACH;
        let over_x = x > x0 - BUSH_REACH && x < x1 + BUSH_REACH;
        if over_z && x < x0 && x0 - x < BUSH_REACH {
            x = (x0 - BUSH_REACH).max(cell.0 as f32 - SHIFT);
        } else if over_z && x > x1 && x - x1 < BUSH_REACH {
            x = (x1 + BUSH_REACH).min(cell.0 as f32 + SHIFT);
        } else if over_x && z < z0 && z0 - z < BUSH_REACH {
            z = (z0 - BUSH_REACH).max(cell.1 as f32 - SHIFT);
        } else if over_x && z > z1 && z - z1 < BUSH_REACH {
            z = (z1 + BUSH_REACH).min(cell.1 as f32 + SHIFT);
        }
    }
    let gap = boxes.iter().map(|b| box_gap(x, z, b)).fold(f32::MAX, f32::min);
    (x, z, (gap / BUSH_REACH).clamp(0.3, 1.))
}

/// How far a point is from a box (0 inside it), by the larger of the two axes' gaps (the reach is square).
pub fn box_gap(x: f32, z: f32, b: &[f32; 4]) -> f32 {
    let dx = (b[0] - x).max(x - b[1]).max(0.);
    let dz = (b[2] - z).max(z - b[3]).max(0.);
    dx.max(dz)
}

/// A run of ledge cells along a row: its lip runs along the run's south edge (the side one jumps down to).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LedgeRun {
    pub row: i32,
    pub from: i32,
    pub to: i32,
}

/// FireRed's behaviour of a ledge jumped southward (MB_JUMP_SOUTH, include/constants/metatile_behaviors.h; 0x38 to
/// 0x3a are the east, west and north ledges).
pub const MB_JUMP_SOUTH: u16 = 0x3b;

/// Every run of FireRed's south ledges (an 'L' cell whose behaviour is MB_JUMP_SOUTH), row by row. A ledge jumped
/// east or west has no lip yet: a lip runs along a row's south edge only (route 4, 7, 14, 24 and Fuchsia City have
/// side ledges).
pub fn ledge_runs(m: &Map) -> Vec<LedgeRun> {
    let mut out = Vec::new();
    let w = m.width();
    let south = |x: usize, z: usize| m.tiles[z].as_bytes()[x] == b'L' && m.behaviors.get(z * w + x).copied() == Some(MB_JUMP_SOUTH);
    for (z, row) in m.tiles.iter().enumerate() {
        let b = row.as_bytes();
        let mut x = 0;
        while x < b.len() {
            if south(x, z) {
                let start = x;
                while x + 1 < b.len() && south(x + 1, z) {
                    x += 1;
                }
                out.push(LedgeRun { row: z as i32, from: start as i32, to: x as i32 });
            }
            x += 1;
        }
    }
    out
}

/// The samples of a height grid (`cols` x `rows`, `res` per tile) where ground is drawn for a model's holes: each
/// hole and the samples beside it (one sample round, so the new ground tucks under the model's own edge).
pub fn hole_fill(holes: &[bool], cols: usize, rows: usize) -> Vec<bool> {
    let mut out = vec![false; holes.len()];
    for j in 0..rows {
        for i in 0..cols {
            if !holes.get(j * cols + i).copied().unwrap_or(false) {
                continue;
            }
            for dj in -1i32..=1 {
                for di in -1i32..=1 {
                    let (ii, jj) = (i as i32 + di, j as i32 + dj);
                    if ii >= 0 && jj >= 0 && (ii as usize) < cols && (jj as usize) < rows {
                        out[jj as usize * cols + ii as usize] = true;
                    }
                }
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every map's lips: one lip cell for every south ledge cell, none for a side ledge (the world data has 49).
    #[test]
    fn lips_run_along_south_ledges_only() {
        let world = firered_native_prototype::World::load(std::path::Path::new("data/world.json")).unwrap();
        let (mut lips, mut south, mut side) = (0, 0, 0);
        for m in &world.maps {
            lips += ledge_runs(m).iter().map(|r| (r.to - r.from + 1) as usize).sum::<usize>();
            for (z, row) in m.tiles.iter().enumerate() {
                for (x, ch) in row.bytes().enumerate() {
                    if ch == b'L' {
                        if m.behaviors[z * m.width() + x] == MB_JUMP_SOUTH { south += 1 } else { side += 1 }
                    }
                }
            }
        }
        assert_eq!(lips, south, "a lip cell for each south ledge cell");
        assert!(south > 0 && side > 0, "south {south}, side {side}");
    }

    fn map(tiles: &[&str], cells: Vec<u16>) -> Map {
        let w = tiles[0].len();
        let json = serde_json::json!({
            "id": "t", "name": "T", "indoor": false, "tiles": tiles, "cells": cells, "behaviors": vec![0; cells.len()],
            "props": [], "warps": [], "connections": [], "npcs": [], "signs": [], "spawn": [0, 0],
            "encounter_types": vec![0; cells.len()], "allow_running": true, "source": "test", "width": w,
        });
        serde_json::from_value(json).expect("a made-up map")
    }

    /// The same made-up map as tools/test_world_gaps_report.py: the rule here and the report's agree.
    #[test]
    fn a_blocked_cell_nothing_shows_gets_what_blocks_it() {
        // Row 0: a tree block at x 0-1 (drawn from its anchor 0,0), a tree cell at x 3 whose anchor (2,0) is not a
        // tree, an open cell at x 2. Row 1: a plain blocked cell at x 0 (a stone is drawn), open elsewhere.
        let tree = 0x0e | 1 << 10;
        let m = map(&["XX.X", "X..."], vec![tree, tree, 1, tree, 0x50 | 1 << 10, 1, 1, 1]);
        let none = |_: i32, _: i32| 0.;
        assert_eq!(fillers(&m, &none, true, &[], false), vec![(Cell(3, 0), Filler::Bush)]);
        // A Let's Go tree beside the block: no kit tree there, and nothing of the Let's Go tree counted here.
        let near = [Vec2::new(0.5, 0.5)];
        assert_eq!(fillers(&m, &none, true, &near, false).iter().map(|f| f.0).collect::<Vec<_>>(), vec![Cell(0, 0), Cell(1, 0), Cell(3, 0)]);
        // On Let's Go ground a block's tree stands over its blocked cells only; a block of walkable tree tops has none.
        assert_eq!(tree_spot(&m, 0, 0, true), Some((0.5, 0.)), "two blocked tree cells in row 0");
        assert_eq!(tree_spot(&m, 0, 0, false), Some((0.5, 0.5)));
        let tops = map(&["..", "XX"], vec![tree, tree, tree, tree]);
        assert_eq!(tree_spot(&tops, 0, 0, true), Some((0.5, 1.)));
        // The area covers (3, 0) well enough: nothing to fill.
        let area = |x: i32, z: i32| if (x, z) == (3, 0) { 0.6 } else { 0. };
        assert!(fillers(&m, &area, true, &[], false).is_empty());
        // A map drawn by its own model (no kit pass): every blocked cell its model leaves bare.
        assert_eq!(fillers(&m, &none, false, &[], false).len(), 4);
    }

    #[test]
    fn a_bush_beside_a_building_stays_clear_of_it() {
        // A house from x 4.5 to 9.7, z 4.35 to 7.9: the bush of cell (7, 4) behind it moves north and is smaller;
        // one far from it stands in its cell at full size.
        let house = [[4.5, 9.7, 4.35, 7.9]];
        let (x, z, s) = bush_spot(Cell(7, 4), &house);
        assert_eq!(x, 7.);
        assert!((z - 3.65).abs() < 1e-4, "{z}");
        assert!(z + BUSH_REACH * s <= 4.35 + 1e-4, "clear of the box: {z} {s}");
        assert_eq!(bush_spot(Cell(1, 1), &house), (1., 1., 1.));
        // Beside the box's east side.
        let (x, _, s) = bush_spot(Cell(10, 6), &house);
        assert!(x - BUSH_REACH * s >= 9.7 - 1e-4, "{x} {s}");
    }

    #[test]
    fn fence_cells_take_the_fence_along_their_run() {
        let fence = 0x284 | 1 << 10;
        let m = map(&["XXX", "..X", "..X"], vec![fence, fence, fence, 1, 1, fence, 1, 1, fence]);
        let f = fillers(&m, &|_, _| 0., false, &[], false);
        assert_eq!(f[0], (Cell(0, 0), Filler::Fence { along_x: true }));
        assert_eq!(f.last().copied(), Some((Cell(2, 2), Filler::Fence { along_x: false })));
    }

    #[test]
    fn ledge_runs_and_hole_fill() {
        let mut m = map(&["XLLX.L"], vec![1; 6]);
        m.behaviors = vec![0, MB_JUMP_SOUTH, MB_JUMP_SOUTH, 0, 0, MB_JUMP_SOUTH];
        assert_eq!(ledge_runs(&m), vec![LedgeRun { row: 0, from: 1, to: 2 }, LedgeRun { row: 0, from: 5, to: 5 }]);
        // A ledge jumped east is no south run.
        m.behaviors[5] = MB_JUMP_SOUTH - 3;
        assert_eq!(ledge_runs(&m), vec![LedgeRun { row: 0, from: 1, to: 2 }]);
        // One hole in a 3x3 grid fills itself and every sample round it.
        let mut holes = vec![false; 9];
        holes[0] = true;
        assert_eq!(hole_fill(&holes, 3, 3), vec![true, true, false, true, true, false, false, false, false]);
    }
}

//! What fills a blocked cell that nothing drawn shows (BL-3101; design WORLD-reads-as-it-plays WR-2, WR-3), and
//! where a ledge's lip runs (BL-3102, WR-5, WR-6). Pure rules over a map's cells, for any outdoor map: one drawn
//! from Let's Go's own area model (the area's cover comes from the import), one dressed with kit pieces on Let's
//! Go's ground (Route 1), or one dressed with kit pieces alone (`kit_pass`, no area). Also the kit's door table: where
//! a way into a building is drawn on a map dressed with kit pieces (BL-3104, WR-10 to WR-12). presentation.rs draws
//! what these say; tools/world_gaps_report.py follows the same rules.
use bevy::math::Vec2;
use firered_native_prototype::{Cell, Map};

/// The tree metatile numbers the game used for every map before the import worked them out (W2): read only for a
/// world.json made before `Map::tree_metatiles`.
pub const LEGACY_TREE_TILES: [u16; 18] = [0x0e, 0x0f, 0x1c, 0x1d, 0x1e, 0x1f, 0x14, 0x15, 0x16, 0x17, 0x24, 0x25, 0x26, 0x27, 0x2aa, 0x2ab, 0x2b2, 0x2ba];

/// Whether a metatile number of this map draws FireRed's tree: the import's answer from the tile data
/// (`Map::tree_metatiles`, tools/import_world.py: its tree layer is tile for tile the tree layer of one of FireRed's
/// own tree metatiles), or the old list for an older import. Whatever it draws, only a blocked cell ever gets a tree
/// or a filler (`tree_spot`, `fillers`).
pub fn is_tree(m: &Map, mid: u16) -> bool {
    match &m.tree_metatiles {
        Some(ids) => ids.contains(&mid),
        None => LEGACY_TREE_TILES.contains(&mid),
    }
}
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
/// must be a tree tile no house, lab or sign covers. In the middle of the block; with `centred` (any map dressed with
/// the kit: on Let's Go's ground since W1, on the kit's own since W2), in the middle of the block's blocked tree
/// cells, so a tree never stands over FireRed's walkable tree tops (WR-4), and none when the block has no blocked
/// tree cell.
pub fn tree_spot(m: &Map, x: i32, z: i32, centred: bool) -> Option<(f32, f32)> {
    if x.rem_euclid(2) != 0 || z.rem_euclid(2) != 0 || !is_tree(m, metatile(m, x, z)) || prop_at(m, x, z, &["house", "lab", "sign"]).is_some() {
        return None;
    }
    // A tree stands only where a blocked cell draws one: an open cell never gets a tree, whatever it draws.
    let cells: Vec<(i32, i32)> = [(x, z), (x + 1, z), (x, z + 1), (x + 1, z + 1)]
        .into_iter()
        .filter(|&(cx, cz)| tile(m, cx, cz) == b'X' && cx < m.width() as i32 && cz < m.height() as i32 && is_tree(m, metatile(m, cx, cz)))
        .collect();
    if cells.is_empty() {
        return None;
    }
    if !centred {
        return Some((x as f32 + 0.5, z as f32 + 0.5));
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
    if is_tree(m, metatile(m, x, z)) {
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

/// A ledge on a map dressed with the kit alone is a raised block of cliff (presentation.rs spawn_map_blocks): its
/// top this high over the ground, its south face this far from the cell's centre. Its lip runs along that edge.
pub const KIT_LEDGE_TOP: f32 = 0.24;
pub const KIT_LEDGE_FRONT: f32 = 0.4;

/// FireRed's arrow warps (MB_EAST/WEST/NORTH/SOUTH_ARROW_WARP, metatile_behaviors.h): the way one walks onto them.
const ARROWS: [(u16, Cell); 4] = [(0x62, Cell(1, 0)), (0x63, Cell(-1, 0)), (0x64, Cell(0, -1)), (0x65, Cell(0, 1))];
/// FireRed's door (MB_WARP_DOOR), walked into northward (lib.rs collision).
pub const MB_WARP_DOOR: u16 = 0x69;

/// A row of the kit's door table (WR-10 to WR-12): where a way into a building is drawn on a map dressed with kit
/// pieces.
#[derive(Clone, Debug, PartialEq)]
pub struct KitDoor {
    /// FireRed's entry tile (the warp's cell): the doorway's first tile one walks in by.
    pub cell: Cell,
    /// The way the player walks into it.
    pub into: Cell,
    /// The middle of the doorway's face the player crosses walking in (x, z): where the door stands.
    pub face: (f32, f32),
    /// FireRed draws a door here (MB_WARP_DOOR); otherwise an open doorway (gates, caves, a museum's arch).
    pub door: bool,
    /// The entry tiles the drawn doorway spans, side by side along its face (`cell` among them): each is walked into
    /// the same way across its own part of the face.
    pub span: Vec<Cell>,
    /// Every warp of the doorway (WR-17), the tiles one only arrives on coming out included.
    pub members: Vec<Cell>,
}

/// The way the player walks into a warp's tile: an arrow warp's own; north for FireRed's door; for another blocked
/// entry tile, from its open side (south first, as a door is); for an open one, towards the building beside it
/// (north first). None when the rule finds no way in.
fn way_in(m: &Map, at: Cell) -> Option<Cell> {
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

/// The door table of a map dressed with kit pieces: one row for every doorway into a building that no house or lab
/// prop covers (those draw their own door).
/// - WR-17: warps into an indoor map that lead to the same place (the same map and arrival tile) and lie within one
///   tile of each other, diagonals counted (and so on, link by link), are one doorway.
/// - A member one can enter from is open ground or FireRed's door (MB_WARP_DOOR); a blocked member that is neither is
///   a tile one only arrives on coming out, and gets no door of its own while the doorway has a member one enters by.
///   A doorway of one warp is drawn as before, wherever it is.
/// - The doorway is drawn once: on the face crossed walking into its first member one can enter from (in the map's
///   warp order), spanning the members beside it walked into the same way (a gate two or three tiles wide is one
///   doorway as wide). A member one enters by that is walked into another way starts a row of its own.
/// - A warp the rule finds no way into has no row (and the tests fail for it).
pub fn kit_doors(m: &Map, indoor: &dyn Fn(&str) -> bool) -> Vec<KitDoor> {
    let warps: Vec<&firered_native_prototype::Warp> = m.warps.iter()
        .filter(|w| indoor(&w.map) && prop_at(m, w.at.0, w.at.1, &["house", "lab"]).is_none())
        .collect();
    let near = |a: Cell, b: Cell| (a.0 - b.0).abs() <= 1 && (a.1 - b.1).abs() <= 1;
    let mut grouped = vec![false; warps.len()];
    let mut out = Vec::new();
    for i in 0..warps.len() {
        if grouped[i] {
            continue;
        }
        // The doorway: every warp linked to this one, link by link.
        let mut group = vec![i];
        grouped[i] = true;
        let mut k = 0;
        while k < group.len() {
            let a = warps[group[k]];
            for (j, b) in warps.iter().enumerate() {
                if !grouped[j] && b.map == a.map && b.to == a.to && near(a.at, b.at) {
                    grouped[j] = true;
                    group.push(j);
                }
            }
            k += 1;
        }
        group.sort();
        let members: Vec<Cell> = group.iter().map(|&j| warps[j].at).collect();
        let enters = |c: Cell| tile(m, c.0, c.1) != b'X' || m.behavior(c) == MB_WARP_DOOR;
        let mut left: Vec<Cell> = if group.len() > 1 && members.iter().any(|c| enters(*c)) {
            members.iter().copied().filter(|c| enters(*c)).collect()
        } else {
            members.clone()
        };
        while !left.is_empty() {
            let first = left.remove(0);
            let Some(into) = way_in(m, first) else { continue };
            // The members beside it along the face, walked into the same way.
            let side = Cell(into.1.abs(), into.0.abs());
            let mut span = vec![first];
            loop {
                let next = left.iter().position(|c| way_in(m, *c) == Some(into) && span.iter().any(|s| (s.0 + side.0 == c.0 && s.1 + side.1 == c.1) || (s.0 - side.0 == c.0 && s.1 - side.1 == c.1)));
                let Some(p) = next else { break };
                span.push(left.remove(p));
            }
            span.sort_by_key(|c| (c.0, c.1));
            let n = span.len() as f32;
            let face = (
                span.iter().map(|c| c.0 as f32).sum::<f32>() / n - into.0 as f32 / 2.,
                span.iter().map(|c| c.1 as f32).sum::<f32>() / n - into.1 as f32 / 2.,
            );
            out.push(KitDoor { cell: first, into, face, door: m.behavior(first) == MB_WARP_DOOR, span, members: members.clone() });
        }
    }
    out
}

/// The kit's stone block on a blocked cell (presentation.rs spawn_map_blocks): the building's own height on a map
/// dressed with the kit alone.
pub const KIT_BLOCK_HIGH: f32 = 0.5;

/// WR-16: the walls of the porch an open entry tile makes. For each open entry tile a door row spans, each of the
/// tile's two faces that are neither the one crossed walking in nor the building's gets a wall (the entry tile and
/// the side the face is on), unless a blocked cell is already beside it or the tile beside it is a doorway too (a
/// warp of the same doorway, or a tile any row spans walked into the same way: doorways side by side are one porch).
pub fn porch_walls(m: &Map, doors: &[KitDoor]) -> Vec<(Cell, Cell)> {
    let mut out = Vec::new();
    for d in doors {
        for &c in d.span.iter().filter(|c| tile(m, c.0, c.1) != b'X') {
            for side in [Cell(d.into.1, d.into.0), Cell(-d.into.1, -d.into.0)] {
                let n = Cell(c.0 + side.0, c.1 + side.1);
                let doorway = d.members.contains(&n) || doors.iter().any(|e| e.into == d.into && e.span.contains(&n));
                if tile(m, n.0, n.1) != b'X' && !doorway {
                    out.push((c, side));
                }
            }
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

    /// W2 over every outdoor map of the world data: every blocked cell of a map dressed with the kit alone is shown,
    /// by a kit piece placed from FireRed's cells or by a filler, and no filler stands on a cell one can walk on.
    #[test]
    fn every_blocked_cell_of_every_kit_map_shows_something() {
        let world = firered_native_prototype::World::load(std::path::Path::new("data/world.json")).unwrap();
        let mut filled = 0;
        for m in world.maps.iter().filter(|m| !m.indoor) {
            let f = fillers(m, &|_, _| 0., true, &[], true);
            filled += f.len();
            for z in 0..m.height() as i32 {
                for x in 0..m.width() as i32 {
                    let shown = kit_covers(m, x, z, &[], true) || f.iter().any(|(c, _)| *c == Cell(x, z));
                    assert!(tile(m, x, z) != b'X' || shown, "{} ({x}, {z}) shows nothing", m.id);
                }
            }
            assert!(f.iter().all(|(c, _)| tile(m, c.0, c.1) == b'X'), "{}: a filler on an open cell", m.id);
        }
        assert!(filled > 0, "the kit maps have cells only a filler shows (W2 counted 122 bare ones)");
    }

    /// W2, WR-17 over every outdoor map: every way into a building belongs to exactly one row of the door table; each
    /// tile a row spans has its part of the face on its own edge, on the side it is walked in from, facing open ground;
    /// and a blocked tile one only arrives on is never spanned while its doorway has a tile one enters by.
    #[test]
    fn every_way_into_a_building_has_its_door_on_its_entry_tile() {
        let world = firered_native_prototype::World::load(std::path::Path::new("data/world.json")).unwrap();
        let indoor = |id: &str| world.map(id).indoor;
        let (mut rows, mut warps, mut grouped) = (0, 0, Vec::new());
        for m in world.maps.iter().filter(|m| !m.indoor) {
            let table = kit_doors(m, &indoor);
            for w in m.warps.iter().filter(|w| indoor(&w.map) && prop_at(m, w.at.0, w.at.1, &["house", "lab"]).is_none()) {
                warps += 1;
                let n = table.iter().filter(|d| d.members.contains(&w.at)).map(|d| d.members.clone()).collect::<std::collections::HashSet<_>>().len();
                assert_eq!(n, 1, "{} {:?}: in {n} doorways", m.id, w.at);
            }
            for d in &table {
                rows += 1;
                let half = d.span.len() as f32 / 2.;
                for s in &d.span {
                    assert!(d.members.contains(s));
                    // This tile's part of the face: its own edge on the side it is walked in from, within the door.
                    let own = (s.0 as f32 - d.into.0 as f32 / 2., s.1 as f32 - d.into.1 as f32 / 2.);
                    let (along, across) = if d.into.0 == 0 { (own.0 - d.face.0, own.1 - d.face.1) } else { (own.1 - d.face.1, own.0 - d.face.0) };
                    assert!(across.abs() < 0.1 && along.abs() < half, "{} {:?}: door off its face", m.id, s);
                    let from = Cell(s.0 - d.into.0, s.1 - d.into.1);
                    assert!(m.in_bounds(from) && !matches!(tile(m, from.0, from.1), b'X' | b'W'), "{} {:?}: the door faces no open tile", m.id, s);
                }
                let enters = |c: &Cell| tile(m, c.0, c.1) != b'X' || m.behavior(*c) == MB_WARP_DOOR;
                if d.members.len() > 1 && d.members.iter().any(enters) {
                    assert!(d.span.iter().all(enters), "{} {:?}: a door on a tile one only arrives on", m.id, d.cell);
                }
                if d.members.len() > d.span.len() {
                    grouped.push(format!("{} {:?}", m.id, d.members));
                }
            }
        }
        eprintln!("door table: {warps} warps, {rows} rows; doorways of several warps drawn on fewer tiles: {grouped:?}");
        assert!(rows > 0 && warps >= rows);
    }

    /// WR-17's kept walk test, over every outdoor map with the game's own movement and warps: from the tile outside each
    /// tile a door row spans, walking straight across its part of the face fires a warp of that doorway, into its
    /// building.
    #[test]
    fn walking_into_every_door_enters_its_building() {
        use firered_native_prototype::{Game, Input};
        let world = firered_native_prototype::World::load(std::path::Path::new("data/world.json")).unwrap();
        let indoor = |id: &str| world.map(id).indoor;
        let (mut walked, mut bad) = (0, Vec::new());
        for m in world.maps.iter().filter(|m| !m.indoor) {
            for d in kit_doors(m, &indoor) {
                let want: Vec<&str> = m.warps.iter().filter(|w| d.members.contains(&w.at)).map(|w| w.map.as_str()).collect();
                for s in &d.span {
                    walked += 1;
                    let from = Cell(s.0 - d.into.0, s.1 - d.into.1);
                    let mut g = Game::new(&world, &m.id);
                    g.position = from;
                    g.elevation = m.elevation(from);
                    g.facing = d.into;
                    for _ in 0..240 {
                        g.tick(&world, Input { direction: Some(d.into), ..Default::default() });
                        if g.map != m.id {
                            break;
                        }
                    }
                    if !want.contains(&g.map.as_str()) {
                        bad.push(format!("{} {:?} walked {:?}: at {} {:?}", m.id, s, d.into, g.map, g.position));
                    }
                }
            }
        }
        eprintln!("walk test: {walked} door tiles walked into, {} failed", bad.len());
        assert!(bad.is_empty(), "{}", bad.join("\n"));
        assert!(walked > 0);
    }

    #[test]
    fn warps_to_one_place_side_by_side_are_one_doorway() {
        // Celadon City's back door in small: an open arrow tile (1, 0) the player enters by, and the blocked tiles
        // (0, 1) and (2, 1) one arrives on, all to the same place: one row, on (1, 0) only. A warp elsewhere to the
        // same place, two tiles off, is a doorway of its own.
        let mut m = map(&[".....", "XXXXX"], vec![1, 1, 1, 1, 1, 1 << 10, 1 << 10, 1 << 10, 1 << 10, 1 << 10]);
        m.behaviors[1] = 0x65;
        let warp = |x, z| firered_native_prototype::Warp { at: Cell(x, z), map: "in".into(), to: Cell(2, 1), source_index: 0 };
        m.warps = vec![warp(0, 1), warp(1, 0), warp(2, 1), warp(4, 1)];
        let t = kit_doors(&m, &|_| true);
        assert_eq!(t.len(), 2, "{t:?}");
        assert_eq!((t[0].cell, t[0].span.clone(), t[0].face), (Cell(1, 0), vec![Cell(1, 0)], (1., -0.5)));
        assert_eq!(t[0].members, vec![Cell(0, 1), Cell(1, 0), Cell(2, 1)]);
        // (4, 1): two tiles from (2, 1), a doorway of its own, walked into from its open side as before.
        assert_eq!((t[1].cell, t[1].into, t[1].span.clone()), (Cell(4, 1), Cell(0, 1), vec![Cell(4, 1)]));
        // Two open arrow tiles side by side to one place: one row as wide as both.
        let mut g = map(&["..", "XX"], vec![1, 1, 1 << 10, 1 << 10]);
        g.behaviors = vec![0x65, 0x65, 0, 0];
        g.warps = vec![warp(0, 0), warp(1, 0)];
        let t = kit_doors(&g, &|_| true);
        assert_eq!((t.len(), t[0].span.clone(), t[0].face), (1, vec![Cell(0, 0), Cell(1, 0)], (0.5, -0.5)));
    }

    /// WR-16 over every outdoor map: no open entry tile has a side face with nothing beside it and no wall.
    #[test]
    fn every_open_entry_tile_is_a_porch() {
        let world = firered_native_prototype::World::load(std::path::Path::new("data/world.json")).unwrap();
        let indoor = |id: &str| world.map(id).indoor;
        let (mut open, mut walls) = (0, 0);
        for m in world.maps.iter().filter(|m| !m.indoor) {
            let table = kit_doors(m, &indoor);
            let porch = porch_walls(m, &table);
            walls += porch.len();
            for d in &table {
                for &c in d.span.iter().filter(|c| tile(m, c.0, c.1) != b'X') {
                    open += 1;
                    for side in [Cell(d.into.1, d.into.0), Cell(-d.into.1, -d.into.0)] {
                        let n = Cell(c.0 + side.0, c.1 + side.1);
                        let doorway = d.members.contains(&n) || table.iter().any(|e| e.into == d.into && e.span.contains(&n));
                        let shut = tile(m, n.0, n.1) == b'X' || doorway || porch.contains(&(c, side));
                        assert!(shut, "{} {:?}: a free face to {:?} and no wall", m.id, c, side);
                    }
                    // Never a wall on the face crossed walking in, nor on the building's.
                    assert!(!porch.iter().any(|(p, s)| *p == c && (*s == d.into || *s == Cell(-d.into.0, -d.into.1))));
                }
            }
        }
        assert!(open > 0 && walls > 0, "{open} open entry tiles, {walls} walls");
    }

    #[test]
    fn an_open_entry_tile_gets_walls_on_its_free_sides() {
        // Row 1: open entry tiles (1, 1) and (2, 1), both walked into southward towards the building in row 2; (0, 1)
        // is open ground, (3, 1) blocked. One wall: (1, 1)'s west face. None between the two (one doorway), none
        // east of (2, 1) (blocked beside it).
        let mut m = map(&["....", "...X", "XXXX"], vec![1, 1, 1, 1, 1, 1, 1, 1 << 10, 1 << 10, 1 << 10, 1 << 10, 1 << 10]);
        m.behaviors[5] = 0x65;
        m.behaviors[6] = 0x65;
        let warp = |x, z| firered_native_prototype::Warp { at: Cell(x, z), map: "in".into(), to: Cell(0, 0), source_index: 0 };
        m.warps = vec![warp(1, 1), warp(2, 1)];
        let t = kit_doors(&m, &|_| true);
        assert_eq!(porch_walls(&m, &t), vec![(Cell(1, 1), Cell(-1, 0))]);
    }

    /// The import's tree metatiles against what the tile data shows (pokefirered data/tilesets, metatiles.bin: the
    /// same tree layer as FireRed's own trees), for every outdoor map's second tileset: these are trees, and of
    /// 0x2aa, 0x2ab, 0x2b2 and 0x2ba no others are.
    #[test]
    fn the_imported_trees_are_the_ones_the_tile_data_draws() {
        let world = firered_native_prototype::World::load(std::path::Path::new("data/world.json")).unwrap();
        let want: [(&str, &[u16]); 4] = [
            ("secondary/pallet_town", &[0x2aa, 0x2ab, 0x2b2, 0x2ba]),
            // 0x2b9, 0x2bb (and 0x2d0 below, 0xb5 in the general tileset): a tree's right half with its top-right
            // tile left blank (the build session's review, F1).
            ("secondary/viridian_city", &[0x2b8, 0x2b9, 0x2ba, 0x2bb, 0x2bc]),
            ("secondary/cerulean_city", &[0x288, 0x289]),
            ("secondary/lavender_town", &[0x284, 0x2d0, 0x2e8]),
        ];
        let mut seen = 0;
        for m in world.maps.iter().filter(|m| !m.indoor) {
            assert!(m.tree_metatiles.is_some(), "{}: the import names its trees", m.id);
            let own = want.iter().find(|(set, _)| m.tilesets.get(1).map(String::as_str) == Some(*set)).map_or(&[][..], |w| w.1);
            for id in own {
                assert!(is_tree(m, *id), "{} {id:#x} draws the tree", m.id);
            }
            for id in [0x2aa, 0x2ab, 0x2b2, 0x2ba] {
                assert_eq!(is_tree(m, id), own.contains(&id), "{} {id:#x}", m.id);
            }
            // FireRed's own trees, in every tileset.
            assert!([0x0e, 0x0f, 0x14, 0x15, 0xb4, 0xb5].iter().all(|id| is_tree(m, *id)), "{}", m.id);
            seen += usize::from(!own.is_empty());
        }
        assert!(seen >= 4);
    }

    #[test]
    fn only_a_blocked_cell_gets_a_tree() {
        // A 2x2 block of tree metatiles all open: no tree; one of them blocked: a tree over it.
        let mut m = map(&["..", ".."], vec![0x0e; 4]);
        m.tree_metatiles = Some(vec![0x0e]);
        assert_eq!(tree_spot(&m, 0, 0, false), None);
        assert_eq!(tree_spot(&m, 0, 0, true), None);
        m.tiles[1] = ".X".into();
        assert_eq!(tree_spot(&m, 0, 0, true), Some((1., 1.)));
        // An older import without the field reads the old list.
        m.tree_metatiles = None;
        assert!(is_tree(&m, 0x2aa) && !is_tree(&m, 0x288));
    }

    #[test]
    fn kit_doors_stand_on_the_face_one_walks_through() {
        // The same made-up map as tools/test_world_gaps_report.py: a building row on top; (1, 0) FireRed's door,
        // (0, 1) an open tile with a south arrow warp, (2, 1) an open doorway against the building to its north.
        let mut m = map(&["XXX", "...", "..."], vec![1 << 10, 1 << 10, 1 << 10, 1, 1, 1, 1, 1, 1]);
        m.behaviors = vec![0, MB_WARP_DOOR, 0, 0x65, 0, 0x60, 0, 0, 0];
        // Each to its own arrival tile: three doorways, not one (WR-17 links only warps to the same place).
        let warp = |x, z, map: &str| firered_native_prototype::Warp { at: Cell(x, z), map: map.into(), to: Cell(x, z), source_index: 0 };
        m.warps = vec![warp(1, 0, "in"), warp(0, 1, "in"), warp(2, 1, "in"), warp(1, 2, "out")];
        let t = kit_doors(&m, &|id| id == "in");
        assert_eq!(t.len(), 3, "only ways into buildings");
        let row = |cell: Cell, into: Cell, face: (f32, f32), door: bool| KitDoor { cell, into, face, door, span: vec![cell], members: vec![cell] };
        assert_eq!(t[0], row(Cell(1, 0), Cell(0, -1), (1., 0.5), true));
        assert_eq!(t[1], row(Cell(0, 1), Cell(0, 1), (0., 0.5), false));
        assert_eq!(t[2], row(Cell(2, 1), Cell(0, -1), (2., 1.5), false));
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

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
    /// Undergrowth joined to its row: Let's Go's small tree, under and between the trees, for a tree cell. Never in a cave.
    Bush,
    /// FireRed's round bush or hedge (`Map::bush_metatiles`): the kit's bush standing on its own cell, at full size, as FireRed's bush fills
    /// its cell (D-716; lead 12-08: never shoved off it or made smaller, M1's shove is for the undergrowth of tree cells).
    RoundBush,
    /// A section of the place's own fence, along the row or the column the fence runs in.
    Fence { along_x: bool },
    /// The place's signpost.
    Sign,
    /// FireRed's own block: the kit's stone, a whole cell, at any size (D-716): a wall, window or roof panel, a pillar or a rock face
    /// (`Map::stone_metatiles`).
    Stone,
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
/// stone or a fence on any other blocked cell but a way out's path (`path_out`), where nothing stands.
pub fn kit_covers(m: &Map, x: i32, z: i32, lg_trees: &[Vec2], centred: bool) -> bool {
    if prop_at(m, x, z, &["house", "lab", "sign"]).is_some() {
        return true;
    }
    if is_tree(m, metatile(m, x, z)) {
        let (ax, az) = (x - x.rem_euclid(2), z - z.rem_euclid(2));
        return tree_spot(m, ax, az, centred).is_some_and(|(tx, tz)| !lg_trees.iter().any(|t| t.distance(Vec2::new(tx, tz)) < LG_TREE_NEAR));
    }
    !path_out(m).contains(&Cell(x, z))
}

/// Whether FireRed draws a thing of a kind on a blocked cell: a tree, a post or a railing, its own block, a round bush or a hedge, a signpost
/// (what the kit or a filler stands there, `fillers`).
fn of_a_kind(m: &Map, c: Cell) -> bool {
    let mid = metatile(m, c.0, c.1);
    is_tree(m, mid) || is_fence(m, mid) || m.stone_metatiles.contains(&mid) || m.bush_metatiles.contains(&mid) || is_signpost(m, c)
}

/// BUG-c4a18854 (look|berry_forest|trees-as-dirt-blocks): the path a way out to the open is walked out along. From each arrow warp that leads
/// to an outdoor map (`Warp::to_indoor`), on a map that is no cave, the blocked cells straight on in the arrow's direction, up to the map's edge
/// or the first cell of a kind (`of_a_kind`): FireRed draws its path there, blocked by the cell's collision alone (Berry Forest's and Pattern
/// Bush's ways south to the next route, the general tileset's path 219 to 221; the Safari Zone's ways between its areas, 212 and 486). Nothing
/// stands on it: no kit stone (a raised block across the path) and no cave mouth (`kit_pieces`).
pub fn path_out(m: &Map) -> Vec<Cell> {
    let mut out = Vec::new();
    if is_cave(m) {
        return out;
    }
    let on_map = |c: Cell| c.0 >= 0 && c.1 >= 0 && c.0 < m.width() as i32 && c.1 < m.height() as i32;
    for w in m.warps.iter().filter(|w| w.to_indoor == Some(false)) {
        let b = m.behavior(w.at);
        let Some((_, step)) = ARROW_WARPS.iter().find(|(a, _)| *a == b) else { continue };
        let mut c = w.at.offset(*step);
        while on_map(c) && tile(m, c.0, c.1) == b'X' && !of_a_kind(m, c) {
            if !out.contains(&c) {
                out.push(c);
            }
            c = c.offset(*step);
        }
    }
    out
}

/// The blocked cells that nothing drawn shows, and what fills each. `cover(x, z)`: how much of the cell the
/// area's model covers (0 without one); `kit_pass`: whether the kit pieces are placed from the cells on this map;
/// `lg_trees`: the Let's Go trees kept on it; `centred`: the map stands on Let's Go's ground (`tree_spot`); `kinds`:
/// how many kit tree kinds there are. D-703: a blocked tree cell gets its undergrowth even where a kit tree stands over its
/// block (outside a house, lab or sign prop), so no tree row shows air under its crowns.
pub fn fillers(m: &Map, cover: &dyn Fn(i32, i32) -> f32, kit_pass: bool, lg_trees: &[Vec2], centred: bool, kinds: usize) -> Vec<(Cell, Filler)> {
    let mut out = Vec::new();
    let mouths = mouth_cells(m);
    for z in 0..m.height() as i32 {
        for x in 0..m.width() as i32 {
            if tile(m, x, z) != b'X' {
                continue;
            }
            // look|any|filler-stands-in-exit-openings: the blocked cell an arrow warp is walked out through
            // is the exit's opening, where the cave mouth stands; no filler stands in it.
            if mouths.contains(&Cell(x, z)) {
                continue;
            }
            if kit_pass && kit_covers(m, x, z, lg_trees, centred) && !(is_tree(m, metatile(m, x, z)) && prop_at(m, x, z, &["house", "lab", "sign"]).is_none()) {
                continue;
            }
            if cover(x, z) >= SHOWN {
                continue;
            }
            let mid = metatile(m, x, z);
            // D-716: a metatile whose behaviour is a signpost IS a signboard, whatever the map's sign table says.
            let kind = if m.signs.iter().any(|s| s.at == Cell(x, z)) || prop_at(m, x, z, &["sign"]).is_some() || m.behavior(Cell(x, z)) == firered_native_prototype::MB_SIGNPOST {
                Filler::Sign
            } else if is_fence(m, mid) {
                let fence = |x, z| tile(m, x, z) == b'X' && is_fence(m, metatile(m, x, z));
                Filler::Fence { along_x: fence(x - 1, z) || fence(x + 1, z) || !(fence(x, z - 1) || fence(x, z + 1)) }
            } else if is_cave(m) {
                // BUG-29bccbe5 (Rock Tunnel 1F (20, 38): a leaf bush on a rock): a cave's blocked cell is rock, never a bush or a tree.
                Filler::Stone
            } else if m.stone_metatiles.contains(&mid) {
                Filler::Stone
            } else if m.bush_metatiles.contains(&mid) {
                Filler::RoundBush
            } else if is_tree(m, mid) {
                Filler::Bush
            } else {
                // No kind: nothing is drawn (never a stand-in), and the census (tools/world_gaps_report.py `unclassified`) lists the cell by
                // tileset and metatile, for its kind to be added (tools/import_world.py KIND_ANCHORS).
                continue;
            };
            out.push((Cell(x, z), kind));
        }
    }
    out
}

/// A FireRed signpost: a cell whose behaviour is MB_SIGNPOST (metatile_behaviors.h) and that holds a sign event (the post the player
/// reads). Its cell is blocked, but what blocks it is the post itself, standing on the ground (the metatile is the post drawn on the
/// grass): no block is stood under it (stills-8: signs on a raised dirt block).
pub fn is_signpost(m: &Map, c: Cell) -> bool {
    m.behavior(c) == firered_native_prototype::MB_SIGNPOST && m.signs.iter().any(|s| s.at == c)
}

/// BL-3264: every FireRed signpost shows a sign. These are the ones nothing else draws, for the game's signpost: not a
/// cell the area's model has a sign on (`model_signs`: the import's `fit.signs`), not a `sign` prop's cell where the
/// props are drawn from the cells (`from_cells`), and not a cell `fillers` already fills (`filled`).
pub fn bare_signposts(m: &Map, model_signs: &[Cell], from_cells: bool, filled: &[(Cell, Filler)]) -> Vec<Cell> {
    m.signs.iter().map(|s| s.at)
        .filter(|&c| is_signpost(m, c) && !model_signs.contains(&c))
        .filter(|c| !(from_cells && prop_at(m, c.0, c.1, &["sign"]).is_some()) && !filled.iter().any(|f| f.0 == *c))
        .collect()
}

/// How far a bush filler reaches from its centre at full size: its crown fills its own cell and spills at most
/// SPILL beyond it (D-260: a fill never reaches into the cells one walks on, so the walk-through count does not
/// rise). Let's Go's small tree at BUSH_SCALE with its size jitter up to 1.08.
pub const BUSH_REACH: f32 = 0.56;

/// A post or a railing: the general tileset's fence pieces (scenery_fit::FENCES) or a metatile of the map's `fence_metatiles` (D-716).
pub fn is_fence(m: &Map, mid: u16) -> bool {
    super::scenery_fit::FENCES.contains(&mid) || m.fence_metatiles.contains(&mid)
}

/// The most a filler's crown reaches past the edge of its cell (tiles).
pub const SPILL: f32 = 0.22;

/// The scale of a bush filler (presentation.rs): Let's Go's small tree at 0.48.
pub const BUSH_SCALE: f32 = 0.48;

/// A cave (MAP_TYPE_UNDERGROUND) keeps its released look in this release (its fillers are as they were: the small tree at
/// CAVE_BUSH_SCALE, reaching CAVE_BUSH_REACH, moving up to CAVE_SHIFT from a building; its invisible walls are for the look
/// release of the cave's own boulders).
pub const CAVE_BUSH_SCALE: f32 = 0.6;
pub const CAVE_BUSH_REACH: f32 = 0.7;
pub const CAVE_SHIFT: f32 = 0.45;

/// Whether a map is a cave.
pub fn is_cave(m: &Map) -> bool {
    m.map_type == "MAP_TYPE_UNDERGROUND"
}

/// Where a bush filler for `cell` stands and how big (1 is full size), so that it stays clear of every building's
/// drawn box (x0, x1, z0, z1; M1: no undergrowth inside a building). It moves away from a box it would reach into, by
/// up to 0.3 of a tile, and is made smaller when that is not enough or when its crown would reach more than SPILL
/// past its cell into a cell one walks on (`open`, `open_side`; look|outdoor|gaps-left-after-1153: moved toward a blocked
/// cell, a tree beside it, it keeps its size, so the tree cell it stands for stays covered).
pub fn bush_spot(cell: Cell, boxes: &[[f32; 4]], cave: bool, open: &dyn Fn(Cell) -> bool) -> (f32, f32, f32) {
    let (mut x, mut z) = (cell.0 as f32, cell.1 as f32);
    // A cave's bush is as it was (no spill cap).
    let (reach, shift, spill) = if cave { (CAVE_BUSH_REACH, CAVE_SHIFT, f32::MAX / 4.) } else { (BUSH_REACH, 0.3, SPILL) };
    for b in boxes {
        let [x0, x1, z0, z1] = *b;
        // The box beside the cell along one axis (the cell's centre is outside the box).
        let over_z = z > z0 - reach && z < z1 + reach;
        let over_x = x > x0 - reach && x < x1 + reach;
        if over_z && x < x0 && x0 - x < reach {
            x = (x0 - reach).max(cell.0 as f32 - shift);
        } else if over_z && x > x1 && x - x1 < reach {
            x = (x1 + reach).min(cell.0 as f32 + shift);
        } else if over_x && z < z0 && z0 - z < reach {
            z = (z0 - reach).max(cell.1 as f32 - shift);
        } else if over_x && z > z1 && z - z1 < reach {
            z = (z1 + reach).min(cell.1 as f32 + shift);
        }
    }
    let gap = boxes.iter().map(|b| box_gap(x, z, b)).fold(f32::MAX, f32::min);
    // The crown reaches past its cell on the side it moved to: at most SPILL there when that side is walked on.
    let room = |off: f32, side: Cell| if off == 0. || !open(side) { f32::MAX } else { (0.5 + spill - off.abs()) / reach };
    let (dx, dz) = (x - cell.0 as f32, z - cell.1 as f32);
    let spill_room = room(dx, Cell(cell.0 + dx.signum() as i32, cell.1)).min(room(dz, Cell(cell.0, cell.1 + dz.signum() as i32)));
    (x, z, (gap / reach).clamp(0.3, 1.).min(spill_room))
}

/// Whether a filler's crown reaching into `c` would reach into a cell one walks on: any cell that does not block walking,
/// and any cell off the map (the next map's cell, which this one does not know).
pub fn open_side(m: &Map, c: Cell) -> bool {
    c.0 < 0 || c.1 < 0 || c.0 >= m.width() as i32 || c.1 >= m.height() as i32 || tile(m, c.0, c.1) != b'X'
}

/// The cells a map's ways are walked out through, where the kit and Let's Go set a cave mouth (`kit_cave_ways`): the blocked cell an arrow
/// warp leads into, and a cave door's own cell.
pub fn mouth_cells(m: &Map) -> Vec<Cell> {
    kit_cave_ways(m).into_iter().filter(|w| matches!(w.kind, CaveWayKind::Mouth(_))).map(|w| w.cell).collect()
}

/// The boxes a bush filler keeps clear of (`bush_spot`): every building's drawn box, but in a cave a box that holds a way's mouth cell
/// (`mouth_cells`) is a cave mouth's, the rock the filler stands in: the filler keeps clear of the mouth's opening (each mouth cell's square)
/// instead, so the rock beside an exit is undergrowth at full size, never held to 0.3 inside the mouth (Seafoam Islands 1F (5, 22), (31, 22),
/// (33, 22)), and of each cell one walks on in front of that rock (`jamb_fronts`): at full size its crown reached 0.2 into the cell beside
/// the way up to the exit, which one then walked through (BUG-17b513b8, Seafoam Islands 1F (5, 21)); it moves back into the rock instead.
/// Outdoors such a box is a building's (a gatehouse's arrow warps, Saffron's gates): it holds the filler as every building's does (M1).
pub fn filler_boxes(m: &Map, boxes: &[[f32; 4]]) -> Vec<[f32; 4]> {
    if !is_cave(m) {
        return boxes.to_vec();
    }
    let ways: Vec<(Cell, Cell)> = kit_cave_ways(m).into_iter().filter_map(|w| match w.kind { CaveWayKind::Mouth(step) => Some((w.cell, step)), CaveWayKind::Ladder => None }).collect();
    let holds = |b: &[f32; 4], c: &Cell| b[0] <= c.0 as f32 && c.0 as f32 <= b[1] && b[2] <= c.1 as f32 && c.1 as f32 <= b[3];
    let square = |c: Cell| [c.0 as f32 - 0.5, c.0 as f32 + 0.5, c.1 as f32 - 0.5, c.1 as f32 + 0.5];
    let mut out: Vec<[f32; 4]> = boxes.iter().filter(|b| !ways.iter().any(|(c, _)| holds(b, c))).copied().collect();
    let held: Vec<(Cell, Cell)> = ways.into_iter().filter(|(c, _)| boxes.iter().any(|b| holds(b, c))).collect();
    let in_order = |mut cells: Vec<Cell>| {
        cells.sort_by_key(|c| (c.0, c.1));
        cells.dedup();
        cells
    };
    out.extend(in_order(held.iter().map(|w| w.0).collect()).into_iter().map(square));
    out.extend(in_order(held.iter().flat_map(|&(c, step)| jamb_fronts(m, c, step)).collect()).into_iter().map(square));
    out
}

/// The cells one walks on in front of the rock either side of the mouth `c` walked through `step` (its jambs): the cell before each blocked
/// jamb on the side one comes from (Seafoam Islands 1F's exit (6, 22), walked into southward: (5, 21) and (7, 21)).
pub fn jamb_fronts(m: &Map, c: Cell, step: Cell) -> Vec<Cell> {
    let walked = |p: Cell| m.in_bounds(p) && !matches!(tile(m, p.0, p.1), b'X' | b'W');
    [1, -1].into_iter()
        .map(|s| Cell(c.0 + step.1 * s, c.1 + step.0 * s))
        .filter(|&j| m.in_bounds(j) && tile(m, j.0, j.1) == b'X')
        .map(|j| Cell(j.0 - step.0, j.1 - step.1))
        .filter(|&f| walked(f))
        .collect()
}

/// How far a point is from a box (0 inside it), by the larger of the two axes' gaps (the reach is square).
pub fn box_gap(x: f32, z: f32, b: &[f32; 4]) -> f32 {
    let dx = (b[0] - x).max(x - b[1]).max(0.);
    let dz = (b[2] - z).max(z - b[3]).max(0.);
    dx.max(dz)
}

/// A run of ledge cells side by side that drop the same way (the cut's section 3, BL-3121): its lip runs along the
/// run's edge on the drop side. For a ledge dropping south or north the run lies along a row: `row` is its z and
/// `from`..=`to` its x; for one dropping east or west it lies along a column: `row` is its x and `from`..=`to` its z.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LedgeRun {
    pub row: i32,
    pub from: i32,
    pub to: i32,
    /// The way one jumps over it (one cell step).
    pub drop: Cell,
}
impl LedgeRun {
    /// The axis the run lies along (unit, x or z).
    pub fn along(&self) -> Cell {
        if self.drop.1 != 0 { Cell(1, 0) } else { Cell(0, 1) }
    }
    /// The cell of the run at `i` (from..=to).
    pub fn cell(&self, i: i32) -> Cell {
        if self.drop.1 != 0 { Cell(i, self.row) } else { Cell(self.row, i) }
    }
}

/// FireRed's behaviour of a ledge jumped southward (MB_JUMP_SOUTH, include/constants/metatile_behaviors.h; 0x38 to
/// 0x3a are the east, west and north ledges).
pub const MB_JUMP_SOUTH: u16 = 0x3b;

/// The way a ledge cell is jumped over, read from its own behaviour code (MB_JUMP_EAST 0x38, MB_JUMP_WEST 0x39,
/// MB_JUMP_NORTH 0x3a, MB_JUMP_SOUTH 0x3b; FireRed's maps have no north ledge). None for any other cell.
pub fn ledge_drop(m: &Map, x: i32, z: i32) -> Option<Cell> {
    if tile(m, x, z) != b'L' {
        return None;
    }
    match m.behaviors.get(z as usize * m.width() + x as usize).copied()? {
        0x38 => Some(Cell(1, 0)),
        0x39 => Some(Cell(-1, 0)),
        0x3a => Some(Cell(0, -1)),
        MB_JUMP_SOUTH => Some(Cell(0, 1)),
        _ => None,
    }
}

/// Every run of FireRed's ledges, whatever their drop: south and north ones row by row, east and west ones column by
/// column; a run is cells side by side across the drop that drop the same way.
pub fn ledge_runs(m: &Map) -> Vec<LedgeRun> {
    let mut out = Vec::new();
    let (w, h) = (m.width() as i32, m.height() as i32);
    for drop in [Cell(0, 1), Cell(0, -1), Cell(1, 0), Cell(-1, 0)] {
        let rows = if drop.1 != 0 { 0..h } else { 0..w };
        for row in rows {
            let len = if drop.1 != 0 { w } else { h };
            let mut i = 0;
            while i < len {
                let at = |i: i32| if drop.1 != 0 { (i, row) } else { (row, i) };
                if ledge_drop(m, at(i).0, at(i).1) == Some(drop) {
                    let start = i;
                    while i + 1 < len && ledge_drop(m, at(i + 1).0, at(i + 1).1) == Some(drop) {
                        i += 1;
                    }
                    out.push(LedgeRun { row, from: start, to: i, drop });
                }
                i += 1;
            }
        }
    }
    out
}

/// Whether a ground quad of side `step` centred at map-local (`cx`, `cz`) is a ledge's drop face, read from FireRed's own ledge cells
/// (their behaviour code gives the cell and the way it drops), never from how steep the drawn ground happens to be there. The height
/// map steps from a ledge cell's last sample row over the jump edge (the cell's border toward the drop) to the first row of the cell
/// beyond (`Heights::step_ties`), so the face is the quad on either side of that border. `Some(true)`: it is that face; `Some(false)`:
/// a quad of a ledge cell away from the border (level ground); `None`: not in a ledge cell and not touching the border of one, so
/// the caller's own rule for steep ground applies.
pub fn ledge_face_quad(m: &Map, cx: f32, cz: f32, step: f32) -> Option<bool> {
    let (x, z) = (cx.round() as i32, cz.round() as i32);
    if tile(m, x, z) == b'L' && ledge_drop(m, x, z).is_none() {
        panic!("{}: the ledge cell ({x}, {z}) has no jump behaviour: FireRed's ledge cells are all jump cells (0x38..0x3b)", m.id);
    }
    if let Some(d) = ledge_drop(m, x, z) {
        let edge = 0.5 - ((cx - x as f32) * d.0 as f32 + (cz - z as f32) * d.1 as f32);
        return Some(edge < step);
    }
    for d in [Cell(0, 1), Cell(0, -1), Cell(1, 0), Cell(-1, 0)] {
        let (lx, lz) = (x - d.0, z - d.1);
        if ledge_drop(m, lx, lz) == Some(d) {
            let edge = (cx - lx as f32) * d.0 as f32 + (cz - lz as f32) * d.1 as f32 - 0.5;
            return if edge < step { Some(true) } else { None };
        }
    }
    None
}

/// Kind (b) of `edge_quad`: a walked cell's quads against a blocked cell (X). One switch, so the kind can be taken out in one line if the tour shows brown skirts where they do not belong.
pub const EDGE_AGAINST_BLOCKED: bool = true;

/// Whether the ground quad of side `step` centred at map-local (`cx`, `cz`) lies on an EDGE of FireRed's cells, within one quad of the border between (a) a ledge run's END cell and the
/// walked cell beside it along the run, on either side of that border, or (b) a walked cell and a blocked cell (X), on the walked side (the blocked side is `cell_is_face`'s already).
/// Read from FireRed's own cells and behaviour codes alone, so it holds for a map with no `walked_ground` too. A ledge's jump edge (`ledge_face_quad` says `Some(true)`) is not an edge here:
/// the ledge rule owns it. The game turns such a quad into a face when it also rises over `FACE_SLOPE` of its width (`presentation::edge_face`).
pub fn edge_quad(m: &Map, cx: f32, cz: f32, step: f32) -> bool {
    edge_quad_with(m, cx, cz, step, true)
}

/// `edge_quad`, with kind (a) (the walked cell beside a ledge run's end) switched by `ledge_ends`. battle-lawn-slab: on a map whose ground is the game's own height grid
/// (no `walked_ground`) the ramp in the gap beside a ledge row eased down from the ledge's full height, and its steep quads were face too, so the brown face ran down the ramp
/// on a diagonal; there the gap's quads are ground and the face ends square at the run's last cell (`ledge_end_dir`).
pub fn edge_quad_with(m: &Map, cx: f32, cz: f32, step: f32, ledge_ends: bool) -> bool {
    let (x, z) = (cx.round() as i32, cz.round() as i32);
    if !m.in_bounds(Cell(x, z)) || ledge_face_quad(m, cx, cz, step) == Some(true) {
        return false;
    }
    let own = tile(m, x, z);
    let own_drop = ledge_drop(m, x, z);
    let walked = !matches!(own, b'X' | b'W' | b'L');
    for d in [Cell(0, 1), Cell(0, -1), Cell(1, 0), Cell(-1, 0)] {
        let along = (cx - x as f32) * d.0 as f32 + (cz - z as f32) * d.1 as f32;
        if along <= 0.5 - step + 1e-4 {
            continue;
        }
        let n = (x + d.0, z + d.1);
        if walked {
            if EDGE_AGAINST_BLOCKED && tile(m, n.0, n.1) == b'X' {
                return true;
            }
            if let Some(q) = ledge_drop(m, n.0, n.1).filter(|_| ledge_ends) {
                if q.0 * d.0 + q.1 * d.1 == 0 {
                    return true;
                }
            }
        } else if let Some(q) = own_drop {
            if q.0 * d.0 + q.1 * d.1 == 0 && !matches!(tile(m, n.0, n.1), b'X' | b'W' | b'L') {
                return true;
            }
        }
    }
    false
}

/// Whether a quad is in the last column of a run beside a walked cell (`ledge_end_dir`).
#[cfg(test)]
pub fn ledge_end_side(m: &Map, cx: f32, cz: f32, step: f32) -> bool {
    ledge_end_dir(m, cx, cz, step).is_some()
}

/// The way along the run toward the walked cell beside its end (the side the end wall faces).
pub fn ledge_end_dir(m: &Map, cx: f32, cz: f32, step: f32) -> Option<Cell> {
    ledge_end_dir_beside(m, &[], cx, cz, step)
}

/// `ledge_end_dir`, and a blocked cell beside the run that nothing drawn covers (`cover`, the height file's share of each cell the models fill) ends it as a walked cell does:
/// its lawn is seen, so the ramp there tore the run's end into thin wedges standing out of it (Route 1 by (10,6), beside the bare blocked cells of x 8 and 9).
fn ledge_end_dir_beside(m: &Map, cover: &[f32], cx: f32, cz: f32, step: f32) -> Option<Cell> {
    let bare = |x: i32, z: i32| tile(m, x, z) == b'X' && m.in_bounds(Cell(x, z)) && cover.get(z as usize * m.width() as usize + x as usize).is_some_and(|&c| c < BARE_COVER);
    let (x, z) = (cx.round() as i32, cz.round() as i32);
    if !m.in_bounds(Cell(x, z)) || ledge_face_quad(m, cx, cz, step) == Some(true) {
        return None;
    }
    let q = ledge_drop(m, x, z)?;
    [Cell(0, 1), Cell(0, -1), Cell(1, 0), Cell(-1, 0)].into_iter().find(|d| {
        let along = (cx - x as f32) * d.0 as f32 + (cz - z as f32) * d.1 as f32;
        let n = (x + d.0, z + d.1);
        along > 0.5 - step + 1e-4 && q.0 * d.0 + q.1 * d.1 == 0 && (!matches!(tile(m, n.0, n.1), b'X' | b'W' | b'L') || bare(n.0, n.1))
    })
}

/// ledge-ends-torn (BUG-3b2498a7): the end direction the ground drawing uses for a quad: on every map, `ledge_end_dir`. On a map drawn by FireRed's cells (`walked_ground`: Route 1,
/// Pewter) it was left out, so the corners on the gap side read the ramp that eases down in the gap and the end of the ledge was a wedge torn along that ramp; the ledge cell now ends
/// square in a face at its own edge (its gap-side corners read one quad inward) and the ramp keeps its grass top.
pub fn ledge_end_dir_drawn(m: &Map, cover: &[f32], cx: f32, cz: f32, step: f32) -> Option<Cell> {
    ledge_end_dir_beside(m, cover, cx, cz, step)
}
/// A cell the models fill less than this share of shows its ground.
const BARE_COVER: f32 = 0.05;

/// battle-lawn-slab: whether a quad corner (`x`, `z`) of the ledge cell (`ex`, `ez`) whose end wall faces `end_dir` lies on that end's cell edge: its height is read one quad inward.
pub fn on_end_edge(end_dir: Option<Cell>, ex: f32, ez: f32, x: f32, z: f32) -> Option<Cell> {
    end_dir.filter(|d| (x - ex) * d.0 as f32 + (z - ez) * d.1 as f32 > 0.5 - 1e-3)
}

/// The ledge cell of `run` that the point `u` along it (tiles, in the run's frame: the cell `k` spans `k - 0.5 .. k + 0.5`) lies in.
pub fn run_cell_at(run: &LedgeRun, u: f32) -> (i32, i32) {
    let k = (u + 0.5).floor() as i32;
    if run.drop.1 != 0 { (k, run.row) } else { (run.row, k) }
}

/// What the ground drawing asks for a quad centred at (`cx`, `cz`): `ledge_face_quad`, on a map whose ground says it is drawn by FireRed's cells (`walked_ground`) and
/// for a quad inside the map (the quad on the foot side of a jump edge is in a plain cell, not in a ledge cell, and is answered here too).
pub fn ground_quad_ledge_face(m: &Map, covered: &std::collections::HashSet<(i32, i32)>, walked_ground: bool, cx: f32, cz: f32, step: f32) -> Option<bool> {
    if !walked_ground || !m.in_bounds(Cell(cx.round() as i32, cz.round() as i32)) {
        return None;
    }
    let face = ledge_face_quad(m, cx, cz, step);
    // BUG-247379e8: a ledge cell Let's Go's own cliff piece lies over is cliffed by that piece: the game draws no face of its own there.
    if face == Some(true) && ledge_face_owner(m, cx, cz).is_some_and(|c| covered.contains(&c)) {
        return Some(false);
    }
    face
}

/// How far a covered ledge's quads are set back (tiles, straight down) from the ground the height file gives: Let's Go's cliff piece lies ON that ground's
/// own step (the grid is read from the same model), so the quad drawn as plain ground there tied with the piece and hid it (Route 10 (3,65): a flat tan
/// patch, no drop). Set this far back the piece is in front; where a piece does not reach, the ground still stands behind it (no hole).
pub const LEDGE_SET_BACK: f32 = 0.1;

/// The set-back of the ground quad centred at (`cx`, `cz`): `LEDGE_SET_BACK` where it is a face of a covered ledge cell (the quads the game's own face would
/// have been drawn on), else nothing.
pub fn ledge_quad_set_back(m: &Map, covered: &std::collections::HashSet<(i32, i32)>, walked_ground: bool, cx: f32, cz: f32, step: f32) -> f32 {
    if !walked_ground || !m.in_bounds(Cell(cx.round() as i32, cz.round() as i32)) {
        return 0.;
    }
    if ledge_face_quad(m, cx, cz, step) == Some(true) && ledge_face_owner(m, cx, cz).is_some_and(|c| covered.contains(&c)) {
        LEDGE_SET_BACK
    } else {
        0.
    }
}

/// The ledge cell whose jump edge the quad centred at (`cx`, `cz`) is the face of (`ledge_face_quad` said `Some(true)`): the cell itself, or the one beside it that drops onto this cell.
pub fn ledge_face_owner(m: &Map, cx: f32, cz: f32) -> Option<(i32, i32)> {
    let (x, z) = (cx.round() as i32, cz.round() as i32);
    if ledge_drop(m, x, z).is_some() {
        return Some((x, z));
    }
    [Cell(0, 1), Cell(0, -1), Cell(1, 0), Cell(-1, 0)].into_iter().find_map(|d| {
        let (lx, lz) = (x - d.0, z - d.1);
        if ledge_drop(m, lx, lz) == Some(d) { Some((lx, lz)) } else { None }
    })
}

/// D-360 (the cut's section 3): on a map with no ground heights of its own (dressed with the kit), the ground is not
/// raised; the ledge cell itself is a ridge. It rises over its own depth from the ground on the upper side to this
/// height at the edge one jumps over (Route 1's own step is about this much), shows a
/// drop face of that height on the jump side this far from the cell's centre, and its lip runs along that edge.
pub const KIT_LEDGE_TOP: f32 = 0.5;
pub const KIT_LEDGE_FRONT: f32 = 0.4;
/// How far along its run a ridge slopes down to the ground at a run's open end (the end face of a ledge one can walk
/// round reads as a low bank).
pub const KIT_RIDGE_END: f32 = 0.35;

/// A ledge cell's ridge (D-360), in the cell's own frame (its centre at the origin, y up, on the ground): positions,
/// normals and triangles. The top rises from the upper side to `KIT_LEDGE_TOP` at the jump edge, the drop face stands
/// there, and where the run ends on a side the top slopes down to the ground over `KIT_RIDGE_END`.
pub fn kit_ridge(m: &Map, x: i32, z: i32) -> Option<(Vec<[f32; 3]>, Vec<[f32; 3]>, Vec<u32>)> {
    let d = ledge_drop(m, x, z)?;
    let a = if d.1 != 0 { Cell(1, 0) } else { Cell(0, 1) };
    let open_lo = ledge_drop(m, x - a.0, z - a.1) != Some(d);
    let open_hi = ledge_drop(m, x + a.0, z + a.1) != Some(d);
    let (back, front) = (-0.5f32, KIT_LEDGE_FRONT);
    let height = |u: f32, v: f32| {
        let rise = (v - back) / (front - back);
        let lo = if open_lo { ((u + 0.5) / KIT_RIDGE_END).min(1.) } else { 1. };
        let hi = if open_hi { ((0.5 - u) / KIT_RIDGE_END).min(1.) } else { 1. };
        KIT_LEDGE_TOP * rise * lo.min(hi).max(0.)
    };
    // (u along the run, v toward the drop, y) to the cell's frame; a mirrored frame turns the triangles round.
    let world = |u: f32, y: f32, v: f32| [u * a.0 as f32 + v * d.0 as f32, y, u * a.1 as f32 + v * d.1 as f32];
    let mirrored = a.0 * d.1 - a.1 * d.0 < 0;
    let (mut pos, mut nrm, mut idx) = (Vec::new(), Vec::new(), Vec::new());
    let mut quad = |p: [[f32; 3]; 4]| {
        // p: four corners (0,1 one edge; 2,3 the other), triangles (0,2,1) and (1,2,3) face out in the (u, y, v) frame.
        let w: Vec<[f32; 3]> = p.iter().map(|q| world(q[0], q[1], q[2])).collect();
        let e1 = Vec3Like::sub(w[2], w[0]);
        let e2 = Vec3Like::sub(w[1], w[0]);
        let mut n = Vec3Like::cross(e1, e2);
        if mirrored {
            n = [-n[0], -n[1], -n[2]];
        }
        let n = Vec3Like::unit(n);
        let first = pos.len() as u32;
        for q in &w {
            pos.push(*q);
            nrm.push(n);
        }
        if mirrored {
            idx.extend([first, first + 1, first + 2, first + 1, first + 3, first + 2]);
        } else {
            idx.extend([first, first + 2, first + 1, first + 1, first + 2, first + 3]);
        }
    };
    const N: usize = 8;
    for k in 0..N {
        let (u0, u1) = (-0.5 + k as f32 / N as f32, -0.5 + (k + 1) as f32 / N as f32);
        // The sloped top: from the upper side (v = back) to the jump edge (v = front).
        quad([[u0, height(u0, back), back], [u1, height(u1, back), back], [u0, height(u0, front), front], [u1, height(u1, front), front]]);
        // The drop face on the jump side, from the top's edge down to the ground.
        let (h0, h1) = (height(u0, front), height(u1, front));
        if h0 > 0. || h1 > 0. {
            quad([[u1, 0., front], [u0, 0., front], [u1, h1, front], [u0, h0, front]]);
        }
    }
    Some((pos, nrm, idx))
}

/// Small vector helpers for the ridge (world_fill stays free of the renderer's types).
struct Vec3Like;
impl Vec3Like {
    fn sub(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
        [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
    }
    fn cross(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
        [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
    }
    fn unit(a: [f32; 3]) -> [f32; 3] {
        let l = (a[0] * a[0] + a[1] * a[1] + a[2] * a[2]).sqrt().max(1e-6);
        [a[0] / l, a[1] / l, a[2] / l]
    }
}

pub use firered_native_prototype::doors::{way_of, MB_WARP_DOOR};

/// Doors FireRed keeps shut until a script opens them: the warp's cell is blocked (no MB_WARP_DOOR) and the map's script sets the open door's
/// metatile over it. Walking into one does not go in (FireRed's FiveIsland_Meadow scripts.inc 9-35: the Rocket warehouse's door opens with the
/// password and `setmetatile 12, 21`); the doorway is still drawn and still has its building.
#[cfg(test)]
const SHUT_UNTIL_A_SCRIPT: [(&str, Cell); 1] = [("five_isle_meadow", Cell(12, 21))];
#[cfg(test)]
fn shut_until_a_script(m: &Map, c: Cell) -> bool {
    SHUT_UNTIL_A_SCRIPT.iter().any(|(id, at)| *id == m.id && *at == c) && tile(m, c.0, c.1) == b'X' && m.behavior(c) != MB_WARP_DOOR
}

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
            let Some(into) = way_of(m, first) else { continue };
            // The members beside it along the face, walked into the same way.
            let side = Cell(into.1.abs(), into.0.abs());
            let mut span = vec![first];
            loop {
                let next = left.iter().position(|c| way_of(m, *c) == Some(into) && span.iter().any(|s| (s.0 + side.0 == c.0 && s.1 + side.1 == c.1) || (s.0 - side.0 == c.0 && s.1 - side.1 == c.1)));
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

/// stills11-caves-no-exits: FireRed's ways a cave draws in its ground and its rock (pokefirered include/constants/metatile_behaviors.h:72-77).
pub const MB_CAVE_DOOR: u16 = 0x60;
pub const MB_LADDER: u16 = 0x61;
/// MB_EAST_, MB_WEST_, MB_NORTH_, MB_SOUTH_ARROW_WARP, each with the step that takes one through it.
pub const ARROW_WARPS: [(u16, Cell); 4] = [(0x62, Cell(1, 0)), (0x63, Cell(-1, 0)), (0x64, Cell(0, -1)), (0x65, Cell(0, 1))];

/// What the kit stands at a way of a map it alone draws.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CaveWayKind {
    /// Let's Go's cave ladder, on FireRed's ladder cell (MB_LADDER).
    Ladder,
    /// Let's Go's cave mouth, in the rock cell one walks into: a cave door (MB_CAVE_DOOR) or the cell an arrow warp leads into; with the
    /// way one walks through it (the mouth opens towards the cell one comes from).
    Mouth(Cell),
}

/// A way of a map the kit alone draws (stills11-caves-no-exits: Lost Cave, Navel Rock, Mt. Ember and Icefall Cave showed none).
#[derive(Clone, Debug, PartialEq)]
pub struct CaveWay {
    pub kind: CaveWayKind,
    /// The warp's cell.
    pub warp: Cell,
    /// Where the piece stands: the ladder's cell, or the rock cell the mouth is set in.
    pub cell: Cell,
}

/// The ways of a map the kit alone draws: a ladder on each warp FireRed puts on a ladder cell, a mouth in each cave door (walked into the
/// way `doors::way_of` reads it) and in the cell each arrow warp leads into. A cave door the rule finds no way into has no row (the tests
/// fail for it).
pub fn kit_cave_ways(m: &Map) -> Vec<CaveWay> {
    let mut out = Vec::new();
    for w in &m.warps {
        let b = m.behavior(w.at);
        if b == MB_LADDER {
            out.push(CaveWay { kind: CaveWayKind::Ladder, warp: w.at, cell: w.at });
        } else if b == MB_CAVE_DOOR {
            if let Some(into) = way_of(m, w.at) {
                out.push(CaveWay { kind: CaveWayKind::Mouth(into), warp: w.at, cell: w.at });
            }
        } else if let Some((_, step)) = ARROW_WARPS.iter().find(|(a, _)| *a == b) {
            out.push(CaveWay { kind: CaveWayKind::Mouth(*step), warp: w.at, cell: w.at.offset(*step) });
        }
    }
    out
}

/// gate-arch-planks: how deep behind a cave door (MB_CAVE_DOOR) on a map that is no cave the rock cells that show through the arch are dark, tiles.
pub const DOOR_INSIDE_DEPTH: i32 = 3;
/// gate-arch-planks (Route 23's and Route 10's cave gates): the rock cells inside the arch of a cave door on a map that is no cave. FireRed shows the inside of a
/// cave door black; the game's ground drew those blocked cells with the cliff picture, the brown planks one saw through the arch. The cells of the door's own
/// column and the column either side, `DOOR_INSIDE_DEPTH` deep, that one cannot walk on (the way `doors::way_of` reads).
pub fn door_inside_cells(m: &Map) -> Vec<Cell> {
    let mut out: Vec<Cell> = Vec::new();
    if is_cave(m) || m.indoor {
        return out;
    }
    for w in m.warps.iter().filter(|w| m.behavior(w.at) == MB_CAVE_DOOR) {
        let Some(into) = way_of(m, w.at) else { continue };
        let side = Cell(into.1.abs(), into.0.abs());
        for k in 1..=DOOR_INSIDE_DEPTH {
            for l in -1..=1 {
                let c = Cell(w.at.0 + into.0 * k + side.0 * l, w.at.1 + into.1 * k + side.1 * l);
                if m.in_bounds(c) && m.tiles[c.1 as usize].as_bytes()[c.0 as usize] == b'X' && !out.contains(&c) {
                    out.push(c);
                }
            }
        }
    }
    out
}

/// sevii-cave-slabs: where Let's Go stands its cave ladder against its hole, as the offset of the ladder piece's middle from the middle of the
/// warp's cell (x east, z south, tiles; the piece is not turned). READ from a made file of Let's Go's own cave with a ladder: Diglett's Cave's
/// entrance rooms (digletts_cave_north_entrance_1.glb, material ladder001_r023d01): the ladder's footprint is x 5.29 to 6.11, z 3.56 to 4.07 on the
/// warp cell (6, 4), so its middle lies (-0.30, -0.185) from the cell's middle, its width along x and its depth along z, no turn (`LADDER_TURN`).
pub const LADDER_AT: (f32, f32) = (-0.30, -0.185);
/// The turn of the ladder piece about y, radians: Let's Go's ladder in those rooms stands as the kit's piece is cut, width along x.
pub const LADDER_TURN: f32 = 0.;
/// How far below the cave floor the ladder's foot stands in its shaft, and how deep the shaft's dark walls and bottom reach (tiles). Let's Go's ladder
/// stands from 0.85 below the floor to 1.07 above it (the same rooms).
pub const LADDER_FOOT: f32 = 0.45;
pub const SHAFT_DEPTH: f32 = 0.9;
/// Where the ladder piece (`width` along x, `depth` along z) stands in its cell: `LADDER_AT`, kept within the cell's width (the shaft is one cell) and with its
/// near face (the south one, towards the camera behind RED) not past the cell's middle, where RED arrives: the hole's far edge when Let's Go's own
/// offset would reach the middle (it does: 0.07 past it); the piece may lean a hair into the wall behind the cell.
pub fn ladder_stand(width: f32, depth: f32) -> (f32, f32) {
    let (hw, hd) = (width / 2., depth / 2.);
    (LADDER_AT.0.clamp(-0.5 + hw, 0.5 - hw), LADDER_AT.1.min(-hd))
}
/// Whether the kit's ground is drawn over `cell`: not over a ladder's cell (`ladders` = `kit_ladder_cells`), whose shaft stays open.
pub fn ground_drawn(ladders: &[Cell], cell: Cell) -> bool {
    !ladders.contains(&cell)
}
/// The cells of the ladders the kit draws on a map (their shaft is open: the ground is not drawn over them).
pub fn kit_ladder_cells(m: &Map) -> Vec<Cell> {
    kit_pieces(m).into_iter().filter(|w| w.kind == CaveWayKind::Ladder).map(|w| w.cell).collect()
}

/// BUG-c4a18854: the ways of `kit_cave_ways` the kit sets its piece at (presentation.rs spawn_kit_cave_ways): a ladder, a cave door's mouth,
/// and a mouth in a cave's rock. A cave mouth is a cave's: on a map that is no cave an arrow warp's way out is the path walked out along
/// (`path_out`), and no mouth is set in it (Berry Forest's way south had three, grey between the camera and the player, Pattern Bush's six).
pub fn kit_pieces(m: &Map) -> Vec<CaveWay> {
    kit_cave_ways(m).into_iter().filter(|w| is_cave(m) || w.kind == CaveWayKind::Ladder || m.behavior(w.warp) == MB_CAVE_DOOR).collect()
}

/// The kit's stone block on a blocked cell (presentation.rs spawn_map_blocks): the building's own height on a map
/// dressed with the kit alone.
pub const KIT_BLOCK_HIGH: f32 = 0.5;

/// BL-3283: a building is drawn around every door the kit draws (the doors Let's Go's own buildings do not stand on).
/// How far its body reaches along the face past the doorway's ends, and behind the face (cells), how high it stands (tiles).
pub const BODY_REACH: i32 = 5;
pub const BODY_DEEP: i32 = 8;
pub const BODY_HIGH: f32 = 1.5;

/// The rows of the kit's door table the kit draws on this map: every row of `kit_doors` but those a Let's Go building
/// stands on (`drawn`: the cells of the area's own buildings, SF-4), which has its own door.
pub fn drawn_doors(m: &Map, indoor: &dyn Fn(&str) -> bool, drawn: &[Cell]) -> Vec<KitDoor> {
    let mut doors = kit_doors(m, indoor);
    doors.retain(|d| !d.span.iter().chain(d.members.iter()).any(|c| drawn.contains(c)));
    doors
}

/// BL-3283 on a map drawn from Let's Go scenery: the rows of the kit's door table for the entries its import found no Let's Go building for
/// (`fit.no_building`, each entry's middle): each row holding a warp into a building within a tile of an entry (door_rule.kit_body_cells'
/// own choice). The import leaves its fills off those doorways' bodies and draws nothing there; the kit draws the door and the building
/// behind it, as on a map it dresses (Route 16's lower gate's east door (27, 13), the Safari Zone's way out (26, 30), the Celadon Mansion's
/// back door (30, 4): bare ground before).
pub fn doorless_rows(m: &Map, indoor: &dyn Fn(&str) -> bool, entries: &[[f32; 2]]) -> Vec<KitDoor> {
    let near = |c: &Cell| entries.iter().any(|e| (c.0 as f32 - e[0]).abs() <= 1.01 && (c.1 as f32 - e[1]).abs() <= 1.01);
    let mine: Vec<Cell> = m.warps.iter().filter(|w| indoor(&w.map) && near(&w.at)).map(|w| w.at).collect();
    kit_doors(m, indoor).into_iter().filter(|d| d.members.iter().any(|c| mine.contains(c))).collect()
}

/// D-1128: the frame the kit draws round each door of `rows` on a map drawn from Let's Go scenery, BL-3283's body cut down: the cells of the
/// body (`building_body`, and the doorway's own blocked cells) beside the doorway in its own row, each way until the first cell that is not
/// the body's or that a Let's Go building's drawn box (x0, x1, z0, z1) stands over, and the row of those cells straight behind the doorway and
/// them. The rest of the body is left to the fillers, as before (kit stone over the whole body was a bigger change of look than the bare
/// doorway: the Safari Zone's 80 cells).
pub fn door_frame(m: &Map, rows: &[KitDoor], boxes: &[[f32; 4]]) -> Vec<Cell> {
    let under = |c: Cell| boxes.iter().any(|b| b[0] <= c.0 as f32 && c.0 as f32 <= b[1] && b[2] <= c.1 as f32 && c.1 as f32 <= b[3]);
    let mut out: Vec<Cell> = Vec::new();
    for d in rows {
        let body = building_body(m, d);
        // The doorway's own blocked cells (warps one only arrives on: the Celadon Mansion's (29, 5) and (31, 5)) are the frame's too.
        let framed = |c: Cell| (body.contains(&c) || (d.members.contains(&c) && m.in_bounds(c) && tile(m, c.0, c.1) == b'X')) && !under(c);
        let side = Cell(d.into.1.abs(), d.into.0.abs());
        let along = |c: &Cell| c.0 * side.0 + c.1 * side.1;
        let (Some(&lo), Some(&hi)) = (d.span.iter().min_by_key(|c| along(c)), d.span.iter().max_by_key(|c| along(c))) else { continue };
        let mut front: Vec<Cell> = d.span.clone();
        for (from, step) in [(lo, Cell(-side.0, -side.1)), (hi, side)] {
            let mut c = from.offset(step);
            while framed(c) {
                front.push(c);
                out.push(c);
                c = c.offset(step);
            }
        }
        out.extend(front.iter().map(|c| c.offset(d.into)).filter(|&c| framed(c)));
    }
    let mut seen: Vec<Cell> = Vec::new();
    out.retain(|c| if seen.contains(c) { false } else { seen.push(*c); true });
    out
}

/// plain-blocks: the frame cells (`door_frame`) the import drew a thing of the map's own on (`drawn`: the cells of its fills, `Heights::fills`) stand no slab: the game
/// draws a 1.5 high block only where nothing of the import's lies. A body cell that took a low rock, fence or bush shows that and the ground.
pub fn frame_without_drawn(frame: Vec<Cell>, drawn: Option<&[(i32, i32)]>) -> Vec<Cell> {
    match drawn {
        Some(drawn) => frame.into_iter().filter(|c| !drawn.contains(&(c.0, c.1))).collect(),
        None => frame,
    }
}

/// BL-3283: the building behind a door the kit draws: the blocked cells of FireRed's building, from the cells behind the
/// face and beside it in the face's row, over blocked cells that are no tree, fence, sign or signpost, no further than `BODY_REACH`
/// along the face past the doorway's ends and `BODY_DEEP` behind it. Every door has one: what the door is in.
pub fn building_body(m: &Map, d: &KitDoor) -> Vec<Cell> {
    let side = Cell(d.into.1.abs(), d.into.0.abs());
    let dot = |c: Cell, v: Cell| c.0 * v.0 + c.1 * v.1;
    let (lo, hi) = (d.span.iter().map(|c| dot(*c, side)).min().unwrap_or(0), d.span.iter().map(|c| dot(*c, side)).max().unwrap_or(0));
    let row = dot(d.cell, d.into);
    let ok = |c: Cell| {
        let (a, t) = (dot(c, side), dot(c, d.into) - row);
        m.in_bounds(c) && tile(m, c.0, c.1) == b'X' && !m.terrain_walkable(c) && !d.members.contains(&c)
            && a >= lo - BODY_REACH && a <= hi + BODY_REACH && (0..=BODY_DEEP).contains(&t)
            && !is_tree(m, metatile(m, c.0, c.1)) && !super::scenery_fit::FENCES.contains(&metatile(m, c.0, c.1))
            && prop_at(m, c.0, c.1, &["sign"]).is_none() && !is_signpost(m, c)
    };
    let mut body: Vec<Cell> = Vec::new();
    let mut todo: Vec<Cell> = Vec::new();
    for s in &d.span {
        for c in [s.offset(d.into), s.offset(side), s.offset(Cell(-side.0, -side.1))] {
            todo.push(c);
        }
    }
    while let Some(c) = todo.pop() {
        if body.contains(&c) || !ok(c) {
            continue;
        }
        body.push(c);
        for n in [Cell(1, 0), Cell(-1, 0), Cell(0, 1), Cell(0, -1)] {
            todo.push(c.offset(n));
        }
    }
    body.sort_by_key(|c| (c.1, c.0));
    body
}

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

/// MC-1 (Mt. Moon): a cave has no land past its rock and nothing to stand on beyond its walls, so the ground the game
/// draws for a model's holes stays only over the samples whose cell the player can stand on (`standable` by the cell's
/// column and row); everything else is black, as the area over the walls already is. `step` is a sample's size in tiles.
pub fn keep_standable(fill: &mut [bool], cols: usize, step: f32, standable: &dyn Fn(i32, i32) -> bool) {
    for (n, f) in fill.iter_mut().enumerate() {
        if *f {
            let (i, j) = ((n % cols.max(1)) as f32, (n / cols.max(1)) as f32);
            let (x, z) = ((i + 0.5) * step - 0.5, (j + 0.5) * step - 0.5);
            *f = standable(x.round() as i32, z.round() as i32);
        }
    }
}
/// A map of FireRed's UNDERGROUND type (a cave) has no border fill: no grass or trees past its edge.
pub fn has_border_fill(m: &firered_native_prototype::Map) -> bool {
    !m.indoor && m.map_type != "MAP_TYPE_UNDERGROUND" && m.border.len() == 4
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

/// BUG-65bd525c: the corner heights of a quad of hole ground on a cell one walks on. Its hole sample at the foot of a bank took the bank's top for its far
/// corners and stood over the path as a brown slab: a square that climbs more than `RING_STEP` lies flat at its lowest corner.
pub fn walked_hole_heights(ys: [f32; 4]) -> [f32; 4] {
    let (low, high) = ys.iter().fold((f32::MAX, f32::MIN), |(a, b), y| (a.min(*y), b.max(*y)));
    if high - low > RING_STEP {
        [low; 4]
    } else {
        ys
    }
}

/// A step one sample of ground can hold; a ring sample whose square climbs more is a face of a bank, not ground to tuck under a model's edge.
pub const RING_STEP: f32 = 0.75;
/// BUG-65bd525c (the Route 7 / Saffron border): the ring sample of `hole_fill` at the foot of a bank 3 tiles high was drawn from the bank's top to its foot, as a torn
/// brown slab. A ring sample (no hole itself) whose square spans more than `RING_STEP` (`span(i, j)`: highest less lowest corner) is left to the model; a hole is kept.
pub fn flat_ring(fill: &mut [bool], holes: &[bool], cols: usize, span: &dyn Fn(usize, usize) -> f32) {
    for n in 0..fill.len() {
        if fill[n] && !holes.get(n).copied().unwrap_or(false) && span(n % cols.max(1), n / cols.max(1)) > RING_STEP {
            fill[n] = false;
        }
    }
}

/// How far the border fill reaches past the nearest map in view (tiles; S2, SW-5).
pub const FILL: i32 = 8;

/// Which of the kit's tree kinds stands for the tree block anchored at (x, z) of a map, and its seed (yaw and size
/// jitter): kinds mixed by cell so a row is not one tree repeated (LS-14).
pub fn kit_tree(x: i32, z: i32, kinds: usize) -> (usize, usize) {
    let seed = (x * 31 + z * 17).unsigned_abs() as usize;
    (seed, (seed / 7 + (x / 2 * 3 + z / 2).unsigned_abs() as usize) % kinds.max(1))
}

/// BUG-5d7e1a40: whether all four blocks of a map's border are water: what the map's border fill and the ground past it are made of is sea.
pub fn border_is_water(world: &firered_native_prototype::World, m: &Map) -> bool {
    m.border.len() == 4 && m.border.iter().all(|&b| block_is_water(world, m, b & 0x3ff))
}

/// Whether a metatile of `m` (its number without the collision bits) is WATER: the cells of the map that show it are all water cells (`W`); a block
/// the map shows nowhere (Route 16's border) is judged by the other maps of the same primary tileset, which share the numbers below 0x280. A block
/// no map shows as water, or one shown as water and as land, is not water.
pub fn block_is_water(world: &firered_native_prototype::World, m: &Map, block: u16) -> bool {
    let judge = |map: &Map| -> Option<bool> {
        let (mut wet, mut dry) = (false, false);
        for (&c, ch) in map.cells.iter().zip(map.tiles.iter().flat_map(|row| row.bytes())) {
            if c & 0x3ff == block {
                if ch == b'W' {
                    wet = true;
                } else {
                    dry = true;
                }
            }
        }
        (wet || dry).then_some(wet && !dry)
    };
    if let Some(own) = judge(m) {
        return own;
    }
    if block >= 0x280 {
        return false;
    }
    let mut wet = false;
    for other in world.maps.iter().filter(|o| !o.indoor && o.tilesets.first() == m.tilesets.first()) {
        match judge(other) {
            Some(true) => wet = true,
            Some(false) => return false,
            None => {}
        }
    }
    wet
}

/// BUG-b2b70abb (route24-tongue): whether the fill cell at `(lx, lz)` (in the frame of the map `m` whose border pattern it shows) lies past an edge of `m`
/// where the map's own edge cell is WATER and no other map holds the cell: the water runs on past the edge, so the fill there is the map's water, not a
/// grass lawn laid over the river's end (Route 24's east river, z 27 to 39: a flat grass tongue 8 cells long with a straight cut edge, over a striped floor).
/// A cell inside the map (a neighbour not drawn, whose border pattern stands in) is not past an edge and is not this rule's.
pub fn runs_on_water(m: &Map, lx: i32, lz: i32) -> bool {
    let (w, h) = (m.width() as i32, m.height() as i32);
    let past = lx < 0 || lz < 0 || lx >= w || lz >= h;
    past && tile(m, lx.clamp(0, w - 1), lz.clamp(0, h - 1)) == b'W'
}

/// One cell of the border fill (S2, SW-5): `at` in the frame the maps are placed in; `owner` the index in `around`
/// of the map whose border pattern it shows, `local` the cell in that map's frame; `tree` (seed, kind) when a kit tree
/// stands on it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FillCell {
    pub at: (i32, i32),
    pub owner: usize,
    pub local: (i32, i32),
    pub tree: Option<(usize, usize)>,
    /// FireRed's border block here is WATER (`border_is_sea`): the fill cell is sea, not grass.
    pub sea: bool,
}

/// The border fill around the maps drawn (`drawn`, ids): every cell outside them, out to `FILL` from the nearest,
/// and what it shows. `around` (id, offset) holds the drawn maps and the ring of maps just past them, placed in one
/// frame; `modelled(id)`: the map is drawn by Let's Go's own area model, which has land of its own past its edge (no
/// trees in its fill); `kinds`: how many kit tree kinds there are.
///
/// D-347 (SW-5): what a cell shows never depends on which map is current. A cell is the map's it lies in (one of
/// `around` not drawn: its border pattern stands in for it), else the nearer map's, by straight-line distance to the
/// map's edge, and between maps equally near the one whose id sorts first; never the current map's for being
/// current. The pattern, and the kind and jitter of a tree on it, go by the owner's own cells (its border pattern
/// repeats from its corner, as in FireRed), never by the frame the maps happen to be placed in.
pub fn border_cells(world: &firered_native_prototype::World, drawn: &[String], around: &[(String, bevy::math::Vec3)], modelled: &dyn Fn(&str) -> bool, kinds: usize) -> Vec<FillCell> {
    border_cells_to(world, drawn, around, modelled, kinds, FILL)
}

/// `border_cells` out to `reach` past the maps drawn: past `FILL` every cell of the rectangle round them all (the far ground has no notch), with trees only
/// within `FILL` as before.
pub fn border_cells_to(world: &firered_native_prototype::World, drawn: &[String], around: &[(String, bevy::math::Vec3)], modelled: &dyn Fn(&str) -> bool, kinds: usize, reach: i32) -> Vec<FillCell> {
    type Rect<'a> = (usize, &'a Map, i32, i32, i32, i32);
    let rects: Vec<Rect> = around
        .iter()
        .enumerate()
        .map(|(i, (id, o))| {
            let m = world.map(id);
            (i, m, o.x.round() as i32, o.z.round() as i32, m.width() as i32, m.height() as i32)
        })
        .filter(|r| has_border_fill(r.1))
        .collect();
    let shown: Vec<&Rect> = rects.iter().filter(|r| drawn.contains(&r.1.id)).collect();
    let mut out = Vec::new();
    if shown.is_empty() {
        return out;
    }
    let lo = (shown.iter().map(|r| r.2).min().unwrap() - reach, shown.iter().map(|r| r.3).min().unwrap() - reach);
    let hi = (shown.iter().map(|r| r.2 + r.4).max().unwrap() + reach, shown.iter().map(|r| r.3 + r.5).max().unwrap() + reach);
    // The drawn maps' rectangles, found once (not a map lookup per cell: #746, the fill is made ahead a slice a frame).
    let drawn_rects: Vec<(i32, i32, i32, i32)> = around
        .iter()
        .filter(|(id, _)| drawn.contains(id))
        .map(|(id, o)| {
            let m = world.map(id);
            (o.x.round() as i32, o.z.round() as i32, m.width() as i32, m.height() as i32)
        })
        .collect();
    let inside = |x: i32, z: i32| drawn_rects.iter().any(|&(ox, oz, w, h)| {
        let (lx, lz) = (x - ox, z - oz);
        lx >= 0 && lz >= 0 && lx < w && lz < h
    });
    let mut water: std::collections::HashMap<(usize, u16), bool> = std::collections::HashMap::new();
    for z in lo.1..hi.1 {
        for x in lo.0..hi.0 {
            if inside(x, z) {
                continue;
            }
            // How far the cell is past a map's edge, along each axis (0 inside it).
            let gap = |r: &Rect| ((r.2 - x).max(x - (r.2 + r.4 - 1)).max(0), (r.3 - z).max(z - (r.3 + r.5 - 1)).max(0));
            let close = shown.iter().any(|r| gap(r).0.max(gap(r).1) <= FILL);
            if !close && reach <= FILL {
                continue;
            }
            let Some(r) = rects.iter().min_by_key(|r| {
                let (dx, dz) = gap(r);
                (dx * dx + dz * dz, r.1.id.as_str())
            }) else {
                continue;
            };
            let (i, m, ox, oz, _, _) = *r;
            let (lx, lz) = (x - ox, z - oz);
            let block = m.border[(lx.rem_euclid(2) + 2 * lz.rem_euclid(2)) as usize] & 0x3ff;
            let sea = *water.entry((i, block)).or_insert_with(|| block_is_water(world, m, block)) || runs_on_water(m, lx, lz);
            let tree = (close && !sea && !modelled(&m.id) && is_tree(m, block) && lx.rem_euclid(2) == 0 && lz.rem_euclid(2) == 0).then(|| kit_tree(lx, lz, kinds));
            out.push(FillCell { at: (x, z), owner: i, local: (lx, lz), tree, sea });
        }
    }
    out
}

/// A person drawn in view (RC-10, BL-3140): the map it belongs to, the cell it stands on in the current map's frame,
/// its local id and its picture.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Shown {
    pub map: String,
    pub at: (i32, i32),
    pub local_id: u16,
    pub graphics: String,
}

/// RC-10 (BL-3140; the trees' rule, D-347): the people drawn from the current map, `maps` being the maps drawn with
/// their places (presentation.rs in_view). The current map's people, and the people of every drawn neighbouring
/// outdoor map standing at their places, so a place shows the same people from either side of a border. Only the
/// current map's people move, look and can be talked to; the others stand until the player is in their map.
///
/// `seen(map, person)`: whether a neighbouring map's person is drawn from outside
/// (firered_native_prototype::actors::Data::seen_from_outside: by its hide flag as it stands).
pub fn people_in_view(
    world: &firered_native_prototype::World,
    current: &str,
    maps: &[(String, bevy::math::Vec3)],
    seen: &dyn Fn(&str, &firered_native_prototype::Npc) -> bool,
) -> Vec<Shown> {
    let mut out = Vec::new();
    for (id, o) in maps {
        let m = world.map(id);
        if id != current && (m.indoor || world.map(current).indoor) {
            continue;
        }
        for n in m.npcs.iter().filter(|n| !n.invisible && (id == current || seen(id, n))) {
            out.push(Shown { map: id.clone(), at: (o.x.round() as i32 + n.at.0, o.z.round() as i32 + n.at.1), local_id: n.local_id, graphics: n.graphics.clone() });
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The border fill of one map alone: its fill cells, all owned by it.
    fn fill_of(world: &firered_native_prototype::World, id: &str) -> Vec<FillCell> {
        border_cells(world, &[id.to_string()], &[(id.to_string(), bevy::math::Vec3::ZERO)], &|_| false, 3)
    }

    /// gate-arch-planks: Route 23's and Route 10's cave gates showed brown planks in the arch (the cliff picture on the blocked cells behind the door).
    /// Those cells are the door's inside, dark; a cell one walks on, or one beside the gate, is not.
    #[test]
    fn the_rock_cells_behind_a_cave_door_are_its_dark_inside() {
        let world = firered_native_prototype::World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        let r23 = door_inside_cells(world.map("route23"));
        assert!(r23.contains(&Cell(5, 27)), "the cell straight behind Route 23's cave door: {r23:?}");
        assert!(!r23.contains(&Cell(5, 28)), "the door's own cell is walked on");
        assert!(r23.iter().all(|c| world.map("route23").behavior(*c) != MB_CAVE_DOOR));
        let r10 = door_inside_cells(world.map("route10"));
        assert!(!r10.is_empty(), "Route 10's cave gate has an inside");
        assert!(door_inside_cells(world.map("viridian")).is_empty(), "a map with no cave door has none");
    }

    /// BUG-5d7e1a40: where FireRed's border block is the sea (0x1d9: Route 19, Route 20, Vermilion and the other sea routes) the fill past an open edge
    /// is sea, not grass: every cell of such a map's fill says so, and none of them stands a tree.
    #[test]
    fn a_map_whose_border_is_the_sea_has_a_sea_fill() {
        let world = firered_native_prototype::World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        for id in ["route12", "route13", "route14", "route16", "route17", "route18", "route19", "route20", "route21_north", "route21_south", "cinnabar_island", "vermilion"] {
            assert_eq!(world.map(id).border, vec![473; 4], "{id}: FireRed's border is the sea block");
            let cells = fill_of(&world, id);
            assert!(!cells.is_empty(), "{id}: no fill");
            let grass = cells.iter().filter(|c| !c.sea).count();
            assert_eq!(grass, 0, "{id}: {grass} of {} fill cells are grass where FireRed's border is the sea", cells.len());
            assert!(cells.iter().all(|c| c.tree.is_none()), "{id}: a tree stands in the sea");
        }
    }

    /// Route 16 (and One Island): the border is the sea block, but no cell of the map's own shows that block. Its fill is judged sea from the
    /// border and the other maps of the same tileset, not from its own cells.
    #[test]
    fn a_sea_border_map_whose_own_cells_hold_no_sea_block_has_a_sea_fill() {
        let world = firered_native_prototype::World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        let m = world.map("route16");
        assert_eq!(m.border, vec![473; 4]);
        assert!(!m.cells.iter().any(|c| c & 0x3ff == 473), "premise: Route 16 draws no block 473 of its own");
        assert!(block_is_water(&world, m, 473), "block 473 is water by the other maps");
        let cells = fill_of(&world, "route16");
        assert!(!cells.is_empty() && cells.iter().all(|c| c.sea), "Route 16's fill is sea");
        assert!(!block_is_water(&world, m, 20), "a tree block is not water");
    }

    /// A map whose border is trees (land) keeps its grass fill.
    #[test]
    fn a_map_whose_border_is_land_keeps_its_grass_fill() {
        let world = firered_native_prototype::World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        let mut checked = 0;
        for m in world.maps.iter().filter(|m| !m.indoor && m.border.len() == 4 && m.border.iter().all(|&b| is_tree(m, b & 0x3ff))) {
            let cells = fill_of(&world, &m.id);
            // A land border keeps its grass, but where the map's own edge cell is water the fill is the water running on (`runs_on_water`).
            assert!(cells.iter().all(|c| c.sea == runs_on_water(m, c.local.0, c.local.1)), "{}: a land border (blocks {:?}) gave a sea fill beside dry land", m.id, m.border);
            checked += 1;
        }
        assert!(checked >= 15, "{checked} maps checked");
        assert!(fill_of(&world, "pallet").iter().any(|c| c.tree.is_some()), "Pallet Town's trees stand in its fill");
    }

    /// route24-tongue (BUG-b2b70abb): Route 24's east edge cells z 27 to 39 are the river; no map lies past them (Route 25 joins at z 0 to 19). The fill
    /// past those cells is water, not a lawn; past the dry cells of the same edge it is grass still.
    #[test]
    fn the_fill_past_a_rivers_end_is_water_not_a_lawn() {
        let world = firered_native_prototype::World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        let m = world.map("route24");
        assert!(!block_is_water(&world, m, m.border[0] & 0x3ff), "premise: Route 24's border is land");
        let cells = fill_of(&world, "route24");
        let past_river: Vec<&FillCell> = cells.iter().filter(|c| c.local.0 >= 24 && (27..=39).contains(&c.local.1)).collect();
        assert!(past_river.len() >= 13 * 8, "{} cells past the river", past_river.len());
        assert!(past_river.iter().all(|c| c.sea && c.tree.is_none()), "a lawn lies over the river's end");
        let dry: Vec<&FillCell> = cells.iter().filter(|c| c.local.0 >= 24 && (20..=26).contains(&c.local.1)).collect();
        assert!(!dry.is_empty() && dry.iter().all(|c| !c.sea), "the dry edge keeps its grass");
    }

    /// The rule for any map: an edge cell that is water makes the fill past it water; a corner takes the corner cell's own kind.
    #[test]
    fn runs_on_water_reads_the_edge_cell_the_cell_lies_past() {
        let world = firered_native_prototype::World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        let m = world.map("route24");
        assert!(runs_on_water(m, 24, 30) && runs_on_water(m, 31, 39), "past the river");
        assert!(!runs_on_water(m, 24, 26), "past a dry edge cell");
        assert!(!runs_on_water(m, 23, 30), "inside the map is not past an edge");
        assert!(runs_on_water(m, 24, 40), "a corner takes the corner cell's own kind: (23, 39) is water");
        assert!(!runs_on_water(m, 24, -1), "a corner over a dry cell is dry: (23, 0)");
    }

    /// stills11-caves-no-exits (the 40 caves of stills-11 the kit alone draws: Lost Cave 15, Navel Rock 8, Mt. Ember 13, Icefall Cave 4): every warp on a ladder cell
    /// gets the kit's ladder on that cell, every cave door its mouth in that cell walked into from the open side, and every arrow warp its
    /// mouth in the rock cell the arrow leads into, on the real world.json; one way per such warp, none for another warp.
    #[test]
    fn every_way_of_a_kit_cave_gets_its_piece() {
        let world = firered_native_prototype::World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        let caves = ["lost_cave_entrance", "lost_cave_room1", "lost_cave_room2", "lost_cave_room3", "lost_cave_room4", "lost_cave_room5",
            "lost_cave_room6", "lost_cave_room7", "lost_cave_room8", "lost_cave_room9", "lost_cave_room10", "lost_cave_room11", "lost_cave_room12",
            "lost_cave_room13", "lost_cave_room14", "navel_rock_1f", "navel_rock_b1f", "navel_rock_base", "navel_rock_base_path_b1f",
            "navel_rock_base_path_b2f", "navel_rock_base_path_b3f", "navel_rock_base_path_b10f", "navel_rock_base_path_b11f", "mt_ember_exterior",
            "mt_ember_ruby_path_1f", "mt_ember_ruby_path_b1f", "mt_ember_ruby_path_b1f_stairs", "mt_ember_ruby_path_b2f", "mt_ember_ruby_path_b2f_stairs",
            "mt_ember_ruby_path_b3f", "mt_ember_ruby_path_b4f", "mt_ember_ruby_path_b5f", "mt_ember_summit", "mt_ember_summit_path_1f",
            "mt_ember_summit_path_2f", "mt_ember_summit_path_3f", "icefall_cave_1f", "icefall_cave_b1f", "icefall_cave_back", "icefall_cave_entrance"];
        for id in caves {
            let m = world.map(id);
            let ways = kit_cave_ways(m);
            assert!(!ways.is_empty(), "{id}: a way of the cave");
            for w in &m.warps {
                let b = m.behavior(w.at);
                let mine: Vec<&CaveWay> = ways.iter().filter(|c| c.warp == w.at).collect();
                if b == MB_LADDER {
                    assert_eq!(mine, vec![&CaveWay { kind: CaveWayKind::Ladder, warp: w.at, cell: w.at }], "{id}: ladder {:?}", w.at);
                } else if b == MB_CAVE_DOOR {
                    let into = way_of(m, w.at).unwrap_or_else(|| panic!("{id}: the cave door {:?} has no way into it", w.at));
                    assert!(m.terrain_walkable(Cell(w.at.0 - into.0, w.at.1 - into.1)), "{id}: one walks into {:?} from an open cell", w.at);
                    assert_eq!(mine, vec![&CaveWay { kind: CaveWayKind::Mouth(into), warp: w.at, cell: w.at }], "{id}: cave door {:?}", w.at);
                } else if let Some((_, step)) = ARROW_WARPS.iter().find(|(a, _)| *a == b) {
                    assert_eq!(mine, vec![&CaveWay { kind: CaveWayKind::Mouth(*step), warp: w.at, cell: w.at.offset(*step) }], "{id}: way out {:?}", w.at);
                } else {
                    assert!(mine.is_empty(), "{id}: no piece on the warp {:?} (behaviour {b:#x})", w.at);
                }
            }
        }
        // Lost Cave's first room: its ladder up, its cave door and its three arrow ways out.
        let room1: Vec<CaveWayKind> = kit_cave_ways(world.map("lost_cave_room1")).iter().map(|w| w.kind).collect();
        assert_eq!(room1.iter().filter(|k| **k == CaveWayKind::Ladder).count(), 1, "{room1:?}");
        assert_eq!(room1.len(), 5, "{room1:?}");
    }

    /// sevii-cave-slabs: the ladder of a cave the kit alone draws stands where Let's Go stands it against its hole (not on the cell's middle, where RED
    /// arrives), and its cell is an open shaft: the ground is not drawn over it.
    #[test]
    fn the_kit_ladder_stands_at_the_hole_edge_and_its_cell_is_open() {
        let (w, d) = (0.83, 0.51);
        let (x, z) = ladder_stand(w, d);
        assert!(x - w / 2. >= -0.5 - 1e-6 && x + w / 2. <= 0.5 + 1e-6, "inside the cell's width: x {x}");
        assert!(z + d / 2. <= 1e-6, "its near face is not past the cell's middle, where RED stands: z {z}");
        assert!(z < -0.2, "against the far edge, not on the middle: z {z}");
        assert_eq!(LADDER_TURN, 0.);
        // The ground is left open on exactly the ladders' cells.
        let world = firered_native_prototype::World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        let room = world.map("lost_cave_entrance");
        let cells = kit_ladder_cells(room);
        assert_eq!(cells.len(), 1, "{cells:?}");
        assert!(!ground_drawn(&cells, cells[0]), "the ladder's own cell is open");
        assert!(ground_drawn(&cells, Cell(cells[0].0 + 1, cells[0].1)) && ground_drawn(&cells, Cell(cells[0].0, cells[0].1 + 1)), "the ground round it is drawn");
        assert!(ground_drawn(&[], Cell(3, 3)));
    }

    /// Every map's lips: one lip cell for every south ledge cell, none for a side ledge (the world data has 49).
    #[test]
    fn every_ledge_cell_has_its_lip_on_its_drop_side() {
        let world = firered_native_prototype::World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        let (mut lips, mut ledges, mut side, mut ridges) = (0, 0, 0, 0);
        for m in world.maps.iter().filter(|m| !m.indoor) {
            let mut covered = std::collections::HashSet::new();
            for r in ledge_runs(m) {
                for i in r.from..=r.to {
                    let c = r.cell(i);
                    // The lip's cell drops the run's way, read from its own behaviour code.
                    assert_eq!(ledge_drop(m, c.0, c.1), Some(r.drop), "{} {c:?}", m.id);
                    assert!(covered.insert((c.0, c.1)), "{} {c:?}: two lips", m.id);
                    lips += 1;
                }
            }
            for z in 0..m.height() as i32 {
                for x in 0..m.width() as i32 {
                    if let Some(d) = ledge_drop(m, x, z) {
                        ledges += 1;
                        side += usize::from(d.0 != 0);
                        assert!(covered.contains(&(x, z)), "{} {x},{z}: a ledge with no lip", m.id);
                        // D-360: its ridge reaches the ledge's height at the jump edge and has a drop face there.
                        let (pos, nrm, idx) = kit_ridge(m, x, z).unwrap();
                        assert!(idx.len() % 3 == 0 && !idx.is_empty() && pos.len() == nrm.len(), "{} {x},{z}", m.id);
                        let along = |p: &[f32; 3]| p[0] * d.0 as f32 + p[2] * d.1 as f32;
                        let top = pos.iter().filter(|p| (along(p) - KIT_LEDGE_FRONT).abs() < 1e-4).map(|p| p[1]).fold(0f32, f32::max);
                        assert!((top - KIT_LEDGE_TOP).abs() < 1e-4, "{} {x},{z}: ridge top {top}", m.id);
                        assert!(pos.iter().all(|p| along(p) <= KIT_LEDGE_FRONT + 1e-4 && p[1] >= 0.), "{} {x},{z}: ridge leaves its cell", m.id);
                        ridges += 1;
                    }
                }
            }
        }
        eprintln!("{ledges} ledge cells on outdoor maps ({side} east or west), {lips} lips, {ridges} ridges");
        assert_eq!(lips, ledges, "a lip on the drop side of every ledge cell");
        assert!(side > 0, "the world data has side ledges");
    }

    /// W2 over every outdoor map of the world data: every blocked cell of a map dressed with the kit alone is shown,
    /// by a kit piece placed from FireRed's cells or by a filler, and no filler stands on a cell one can walk on.
    #[test]
    fn every_blocked_cell_of_every_kit_map_shows_something() {
        let world = firered_native_prototype::World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        let mut filled = 0;
        for m in world.maps.iter().filter(|m| !m.indoor) {
            let f = fillers(m, &|_, _| 0., true, &[], true, 3);
            filled += f.len();
            let path = path_out(m);
            for z in 0..m.height() as i32 {
                for x in 0..m.width() as i32 {
                    let shown = kit_covers(m, x, z, &[], true) || f.iter().any(|(c, _)| *c == Cell(x, z));
                    if path.contains(&Cell(x, z)) {
                        // BUG-c4a18854: a way out's path shows FireRed's path: nothing stands on it.
                        assert!(!shown, "{} ({x}, {z}): something stands on a way out's path", m.id);
                        continue;
                    }
                    assert!(tile(m, x, z) != b'X' || shown, "{} ({x}, {z}) shows nothing", m.id);
                }
            }
            assert!(f.iter().all(|(c, _)| tile(m, c.0, c.1) == b'X'), "{}: a filler on an open cell", m.id);
        }
        assert!(filled > 0, "the kit maps have cells only a filler shows (W2 counted 122 bare ones)");
    }

    /// BUG-c4a18854 (look|berry_forest|trees-as-dirt-blocks), on the real world.json: the two forests the kit alone draws (Berry Forest,
    /// Pattern Bush) draw their trees. Every blocked cell of theirs but a signpost's is a tree (their tilesets' own trees, tools/import_world.py
    /// TREE_ANCHORS: before, none was, and the kit stood its stone on each) or on a way out's path, where nothing stands (the general
    /// tileset's path 219 to 221 south to the next route, before a raised block each); and no cave mouth is set in those ways out (three
    /// stood in Berry Forest's, between the camera and the player), while they are still the ways out the fillers keep clear of.
    #[test]
    fn the_forests_the_kit_draws_show_their_trees_and_their_paths_out() {
        let world = firered_native_prototype::World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        for (id, ways, path) in [("berry_forest", 3, 15), ("pattern_bush", 6, 30)] {
            let m = world.map(id);
            let out = path_out(m);
            assert_eq!(out.len(), path, "{id}: {out:?}");
            assert!(out.iter().all(|c| [219, 220, 221].contains(&metatile(m, c.0, c.1))), "{id}: the path out is FireRed's path");
            let mut trees = 0;
            for z in 0..m.height() as i32 {
                for x in 0..m.width() as i32 {
                    // A signpost's cell shows its sign (Berry Forest's two), never a stone.
                    if tile(m, x, z) != b'X' || out.contains(&Cell(x, z)) || is_signpost(m, Cell(x, z)) {
                        continue;
                    }
                    assert!(is_tree(m, metatile(m, x, z)), "{id} ({x}, {z}): metatile {} is no tree: the kit's stone stands there", metatile(m, x, z));
                    trees += 1;
                }
            }
            assert!(trees > 700, "{id}: {trees} tree cells");
            assert_eq!(kit_cave_ways(m).len(), ways, "{id}: its ways out");
            assert!(kit_pieces(m).is_empty(), "{id}: no cave mouth in a forest's way out");
        }
        // Outdoors, a cave mouth only at a cave door: no map that is no cave has one in an arrow warp's way out.
        for m in world.maps.iter().filter(|m| !m.indoor && !is_cave(m)) {
            assert!(kit_pieces(m).iter().all(|w| m.behavior(w.warp) == MB_CAVE_DOOR || w.kind == CaveWayKind::Ladder), "{}", m.id);
        }
    }

    /// BUG-c4a18854: a way out's path runs from an arrow warp that leads to the open, straight on, to the map's edge or the first cell of a
    /// kind; none from a warp into a building, none in a cave.
    #[test]
    fn a_way_out_to_the_open_is_its_path_up_to_the_first_thing() {
        // Warps south on row 0: (1, 0) and (2, 0) to the open, (3, 0) into a building. (1, 0)'s path stops at the tree at (1, 3); (2, 0)'s
        // runs to the map's edge.
        let mut m = map(&[".....", ".XXXX", ".XXXX", ".XXXX", ".XXXX"],
                        vec![1, 1, 1, 1, 1, 1, 219, 220, 1, 1, 1, 219, 220, 1, 1, 1, 0x0e, 220, 1, 1, 1, 1, 220, 1, 1]);
        m.tree_metatiles = Some(vec![0x0e]);
        let south = |at: Cell, indoor: bool| firered_native_prototype::Warp { at, map: "next".into(), to: Cell(0, 0), source_index: 0, to_indoor: Some(indoor) };
        m.warps = vec![south(Cell(1, 0), false), south(Cell(2, 0), false), south(Cell(3, 0), true)];
        for x in [1, 2, 3] {
            m.behaviors[x] = 0x65;
        }
        let mut got = path_out(&m);
        got.sort_by_key(|c| (c.0, c.1));
        assert_eq!(got, vec![Cell(1, 1), Cell(1, 2), Cell(2, 1), Cell(2, 2), Cell(2, 3), Cell(2, 4)]);
        assert!(!kit_covers(&m, 2, 1, &[], true) && kit_covers(&m, 3, 1, &[], true), "nothing on the path; the kit's stone beside it");
        m.map_type = "MAP_TYPE_UNDERGROUND".into();
        assert!(path_out(&m).is_empty(), "a cave's way out is its mouth");
    }

    /// W2, WR-17 over every outdoor map: every way into a building belongs to exactly one row of the door table; each
    /// tile a row spans has its part of the face on its own edge, on the side it is walked in from, facing open ground;
    /// and a blocked tile one only arrives on is never spanned while its doorway has a tile one enters by.
    #[test]
    fn every_way_into_a_building_has_its_door_on_its_entry_tile() {
        let world = firered_native_prototype::World::load(&firered_native_prototype::game_data("world.json")).unwrap();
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
        let world = firered_native_prototype::World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        let indoor = |id: &str| world.map(id).indoor;
        let (mut walked, mut bad) = (0, Vec::new());
        for m in world.maps.iter().filter(|m| !m.indoor) {
            for d in kit_doors(m, &indoor) {
                let want: Vec<&str> = m.warps.iter().filter(|w| d.members.contains(&w.at)).map(|w| w.map.as_str()).collect();
                for s in d.span.iter().filter(|s| !shut_until_a_script(m, **s)) {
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

    /// BL-3282, BL-3283 over every outdoor map's warps into a building, with the game's own warps: (1) no walkable cell of a
    /// doorway stands beside a warp without one (a cell behind the door's face that does not warp); (2) every door the
    /// kit draws has the building it is in: a body of blocked cells behind its face, no cell behind any spanned cell
    /// walkable, and the cell behind it part of the body; (3) walking onto any cell of a doorway, as the player does,
    /// goes in.
    #[test]
    fn every_door_has_a_building_behind_its_face_and_nothing_walkable_behind_it() {
        use firered_native_prototype::{doors, Game, Input};
        let world = firered_native_prototype::World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        let indoor = |id: &str| world.map(id).indoor;
        let (mut bad, mut doors_seen, mut cells_walked, mut lanes) = (Vec::new(), 0, 0, 0);
        for m in world.maps.iter().filter(|m| !m.indoor) {
            for (c, _) in doors::doorway_cells(m, &indoor) {
                bad.push(format!("{} {c:?}: a walkable cell of a doorway that does not warp", m.id));
            }
            lanes += m.warps.iter().filter(|w| w.source_index == firered_native_prototype::LANE).count();
            for d in kit_doors(m, &indoor) {
                doors_seen += 1;
                let body = building_body(m, &d);
                if body.is_empty() {
                    bad.push(format!("{} {:?}: a door with no building", m.id, d.cell));
                }
                for s in &d.span {
                    let behind = s.offset(d.into);
                    if m.terrain_walkable(behind) && !m.warps.iter().any(|w| w.at == behind) {
                        bad.push(format!("{} {:?}: the cell behind the door's face, {behind:?}, is walkable", m.id, s));
                    } else if !body.contains(&behind) && !is_tree(m, metatile(m, behind.0, behind.1)) && !m.warps.iter().any(|w| w.at == behind) {
                        bad.push(format!("{} {:?}: the cell behind the door's face, {behind:?}, is not the building's", m.id, s));
                    }
                    // The door's face is the edge of the warp cell one steps over: stepping onto the cell goes in.
                    let from = Cell(s.0 - d.into.0, s.1 - d.into.1);
                    if m.in_bounds(from) && m.terrain_walkable(from) && !shut_until_a_script(m, *s) {
                        cells_walked += 1;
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
                        if g.map == m.id {
                            bad.push(format!("{} {:?}: walking onto the door's cell did not go in", m.id, s));
                        }
                    }
                }
            }
        }
        eprintln!("doors: {doors_seen} rows, {cells_walked} cells walked onto, {lanes} doorway cells given their neighbour's warp");
        assert!(bad.is_empty(), "{}", bad.join("
"));
        assert!(doors_seen > 0 && lanes > 0);
    }

    /// BL-3283: Route 2's north gate in FireRed's own cells: the doorway is four cells wide (warps on the middle two),
    /// the building is its block of rows 13 to 18 behind it (no tree of the rows below), and the doorway's outer cells warp.
    #[test]
    fn route_2_north_gate_is_a_doorway_four_wide_in_a_building() {
        let world = firered_native_prototype::World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        let m = world.map("route2");
        let into = |x| m.warps.iter().find(|w| w.at == Cell(x, 13)).map(|w| w.map.as_str());
        for x in 4..=7 {
            assert_eq!(into(x), Some("route2_gate_north"), "{x}");
        }
        let d = kit_doors(m, &|id| world.map(id).indoor).into_iter().find(|d| d.members.contains(&Cell(5, 13))).unwrap();
        assert_eq!((d.into, d.span.len()), (Cell(0, 1), 4));
        let body = building_body(m, &d);
        assert!(body.contains(&Cell(2, 13)) && body.contains(&Cell(9, 13)) && body.contains(&Cell(5, 14)) && body.contains(&Cell(5, 18)), "{body:?}");
        assert!(body.iter().all(|c| (2..=10).contains(&c.0) && (13..=18).contains(&c.1)), "{body:?}");
    }

    #[test]
    fn warps_to_one_place_side_by_side_are_one_doorway() {
        // Celadon City's back door in small: an open arrow tile (1, 0) the player enters by, and the blocked tiles
        // (0, 1) and (2, 1) one arrives on, all to the same place: one row, on (1, 0) only. A warp elsewhere to the
        // same place, two tiles off, is a doorway of its own.
        let mut m = map(&[".....", "XXXXX"], vec![1, 1, 1, 1, 1, 1 << 10, 1 << 10, 1 << 10, 1 << 10, 1 << 10]);
        m.behaviors[1] = 0x65;
        let warp = |x, z| firered_native_prototype::Warp { at: Cell(x, z), map: "in".into(), to: Cell(2, 1), source_index: 0, to_indoor: None };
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
        let world = firered_native_prototype::World::load(&firered_native_prototype::game_data("world.json")).unwrap();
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
        let warp = |x, z| firered_native_prototype::Warp { at: Cell(x, z), map: "in".into(), to: Cell(0, 0), source_index: 0, to_indoor: None };
        m.warps = vec![warp(1, 1), warp(2, 1)];
        let t = kit_doors(&m, &|_| true);
        assert_eq!(porch_walls(&m, &t), vec![(Cell(1, 1), Cell(-1, 0))]);
    }

    /// The import's tree metatiles against what the tile data shows (pokefirered data/tilesets, metatiles.bin: the
    /// same tree layer as FireRed's own trees), for every outdoor map's second tileset: these are trees, and of
    /// 0x2aa, 0x2ab, 0x2b2 and 0x2ba no others are.
    #[test]
    fn the_imported_trees_are_the_ones_the_tile_data_draws() {
        let world = firered_native_prototype::World::load(&firered_native_prototype::game_data("world.json")).unwrap();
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
            // FireRed's own trees, in every map drawn with the general tileset (the trees are its metatiles; the Tanoby Ruins' chambers, dressed with
            // the building tileset, have a few of their own and none of these).
            if m.tilesets.first().map(String::as_str) == Some("primary/general") {
                assert!([0x0e, 0x0f, 0x14, 0x15, 0xb4, 0xb5].iter().all(|id| is_tree(m, *id)), "{}", m.id);
            }
            seen += usize::from(!own.is_empty());
        }
        assert!(seen >= 4);
    }

    /// D-703: every blocked tree cell of a row the kit dresses gets its undergrowth, the cells under a kit tree's crown too;
    /// an open cell gets nothing.
    #[test]
    fn every_blocked_tree_cell_the_kit_dresses_gets_undergrowth() {
        // Two rows of tree tiles over an open lawn: the kit stands a tree over each 2x2 block of them.
        let mut m = map(&["XXXXXXXX", "XXXXXXXX", "........"], vec![0x0e; 24]);
        m.tree_metatiles = Some(vec![0x0e]);
        let f = fillers(&m, &|_, _| 0., true, &[], true, 3);
        let mut want: Vec<(Cell, Filler)> = (0..2).flat_map(|z| (0..8).map(move |x| (Cell(x, z), Filler::Bush))).collect();
        let mut got = f.clone();
        want.sort_by_key(|c| (c.0 .1, c.0 .0));
        got.sort_by_key(|c| (c.0 .1, c.0 .0));
        assert_eq!(got, want);
    }

    /// D-716: each cell draws what FireRed draws there, by its metatile's kind and never by a size: a round bush or a hedge is the kit's bush on
    /// its own cell, a post a fence, a signpost's cell a sign (whatever the sign table says), a wall or rock face the block; a cell of no kind draws nothing (the
    /// census lists it), and in a cave every blocked cell of its rock is the block (BUG-29bccbe5: never a bush or a tree).
    #[test]
    fn each_blocked_cell_draws_its_kind_and_a_cell_of_no_kind_draws_nothing() {
        let mut m = map(&["XXXXXX"], vec![5, 1, 2, 7, 9, 238]);
        m.bush_metatiles = vec![5];
        m.stone_metatiles = vec![7];
        m.fence_metatiles = vec![238];
        m.behaviors[2] = firered_native_prototype::MB_SIGNPOST;
        let f = fillers(&m, &|_, _| 0.0, false, &[], false, 3);
        let at = |x| f.iter().find(|c| c.0 == Cell(x, 0)).map(|c| c.1);
        assert_eq!(at(0), Some(Filler::RoundBush), "a round bush is the kit's bush on its own cell");
        assert_eq!(at(1), None, "a cell of no kind draws nothing, never a stand-in");
        assert_eq!(at(2), Some(Filler::Sign));
        assert_eq!(at(3), Some(Filler::Stone), "a wall panel is the block, at any size");
        assert_eq!(at(4), None);
        assert_eq!(at(5), Some(Filler::Fence { along_x: true }), "a post is the fence");
        // In a cave a blocked cell of any kind but a sign or a post is rock.
        m.map_type = "MAP_TYPE_UNDERGROUND".into();
        let f = fillers(&m, &|_, _| 0.0, false, &[], false, 3);
        let kinds: Vec<_> = f.iter().map(|c| (c.0, c.1)).collect();
        assert_eq!(
            kinds,
            vec![
                (Cell(0, 0), Filler::Stone),
                (Cell(1, 0), Filler::Stone),
                (Cell(2, 0), Filler::Sign),
                (Cell(3, 0), Filler::Stone),
                (Cell(4, 0), Filler::Stone),
                (Cell(5, 0), Filler::Fence { along_x: true }),
            ],
            "in a cave the signpost and the post keep their kind, every other blocked cell is rock"
        );
    }

    #[test]
    fn a_blocked_cave_cell_is_rock_never_a_bush_or_a_tree() {
        let world = firered_native_prototype::World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        for m in world.maps.iter().filter(|m| is_cave(m)) {
            let f = fillers(m, &|_, _| 0.0, false, &[], false, 3);
            assert!(!f.iter().any(|(_, k)| matches!(k, Filler::Bush | Filler::RoundBush)), "{}", m.id);
        }
        let f = fillers(world.map("rock_tunnel_1f"), &|_, _| 0.0, false, &[], false, 3);
        assert_eq!(f.iter().find(|c| c.0 == Cell(20, 38)).map(|c| c.1), Some(Filler::Stone));
    }

    /// The lead's ruling on #660 (12-08, M1 gives way): Cerulean's two round bushes the census found bare, (21, 6) and (34, 12), are FireRed's
    /// round bush (the general tileset's metatile 5) in the real world data, and the filler there is the kit's bush on its own cell
    /// (`Filler::RoundBush`, drawn at the cell's centre at full size), never the undergrowth that `bush_spot` shoves clear of a building.
    #[test]
    fn ceruleans_round_bushes_fill_their_own_cells() {
        let world = firered_native_prototype::World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        let cerulean = world.maps.iter().find(|m| m.id == "cerulean").expect("Cerulean City");
        for cell in [Cell(21, 6), Cell(34, 12)] {
            assert_eq!(tile(cerulean, cell.0, cell.1), b'X', "{cell:?} blocks walking");
            assert_eq!(metatile(cerulean, cell.0, cell.1), 5, "{cell:?} is FireRed's round bush");
            assert!(cerulean.bush_metatiles.contains(&5), "the importer found the round bush's kind");
            let f = fillers(cerulean, &|_, _| 0.0, false, &[], false, 3);
            assert_eq!(f.iter().find(|c| c.0 == cell).map(|c| c.1), Some(Filler::RoundBush), "{cell:?}");
        }
    }

    /// The importer's kinds are in the world data: Celadon's wall and window panels (secondary numbers 736 to 740, 761) are the block,
    /// and the general tileset's round bush (5) and post (238) are a bush and a fence only where the map's primary tileset is the general one.
    /// A number is a kind by its picture, not by the number: the Cerulean tileset's 736 and 740 draw the general tileset's wall pieces 60 and
    /// 63 tile for tile (metatiles.bin), so Route 4 has them as the block, and its 737 and 739, its own pictures no anchor draws, are none.
    #[test]
    fn the_world_data_has_the_kinds_the_importer_found() {
        let world = firered_native_prototype::World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        let celadon = world.maps.iter().find(|m| m.tilesets.iter().any(|t| t == "secondary/celadon_city")).expect("a Celadon-tileset map");
        for panel in [736, 737, 738, 739, 740, 761] {
            assert!(celadon.stone_metatiles.contains(&panel), "{panel} is a wall panel of the Celadon tileset");
        }
        let route4 = world.maps.iter().find(|m| m.id == "route4").expect("route4");
        assert_eq!(route4.tilesets, ["primary/general", "secondary/cerulean_city"]);
        assert!(route4.stone_metatiles.contains(&736) && route4.stone_metatiles.contains(&740), "the general wall pieces' pictures");
        assert!(!route4.stone_metatiles.contains(&737) && !route4.stone_metatiles.contains(&739), "Cerulean's own pictures no anchor draws");
        // A primary anchor is matched in maps of its own primary tileset alone.
        for m in &world.maps {
            if m.tilesets.first().is_some_and(|t| t != "primary/general") {
                for (kind, list) in [("stone", &m.stone_metatiles), ("bush", &m.bush_metatiles), ("fence", &m.fence_metatiles)] {
                    assert!(list.iter().all(|&n| n >= 640), "{}: a primary/general {kind} anchor matched in tileset {:?}", m.id, m.tilesets);
                }
            } else if !m.indoor {
                assert!(m.bush_metatiles.contains(&5) && m.fence_metatiles.contains(&238), "{}: the general round bush and post", m.id);
            }
        }
    }

    /// look|any|filler-stands-in-exit-openings: the blocked cell an arrow warp is walked out through is the exit's opening, where the cave mouth
    /// stands; the game's filler stood in it where the drawn things covered it under half (Seafoam Islands 1F (6, 22) and (32, 22), Mt. Moon 1F
    /// (18, 38), Vermilion's way to the dock (22, 35) and (24, 35)). No filler stands there now; the rock round it keeps its own.
    #[test]
    fn no_filler_stands_in_an_exit_opening() {
        let world = firered_native_prototype::World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        let map = |id: &str| world.maps.iter().find(|m| m.id == id).unwrap_or_else(|| panic!("{id}"));
        for (id, cell, jamb) in [("seafoam_islands_1f", Cell(6, 22), true), ("seafoam_islands_1f", Cell(32, 22), true), ("mt_moon_1f", Cell(18, 38), true),
                                 ("vermilion", Cell(22, 35), false), ("vermilion", Cell(24, 35), false)] {
            let m = map(id);
            assert_eq!(tile(m, cell.0, cell.1), b'X', "{id} {cell:?} is blocked");
            let f = fillers(m, &|_, _| 0.0, false, &[], false, 3);
            assert!(!f.iter().any(|c| c.0 == cell), "{id} {cell:?}: no filler in the exit's opening");
            if jamb {
                assert!(f.iter().any(|c| c.0 == Cell(cell.0 - 1, cell.1)), "{id}: the rock beside it keeps its filler");
            }
        }
    }

    /// The rock beside an exit (Seafoam Islands 1F (5, 22)) lies inside the cave mouth's drawn box: its undergrowth was held to 0.3 there, and
    /// showed 0.38 of the side one walks up to. A mouth's box is the rock the filler stands in (`filler_boxes`): the filler keeps clear of the
    /// opening instead, at full size; a building's box still holds it (M1).
    #[test]
    fn the_rock_beside_an_exit_is_undergrowth_at_full_size() {
        let world = firered_native_prototype::World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        let m = world.maps.iter().find(|m| m.id == "seafoam_islands_1f").expect("Seafoam Islands 1F");
        let mouth = [3.84, 8.16, 18.62, 22.5];      // the mouth's drawn box (0.20.5's seafoam_islands_1f_height.json)
        assert!((bush_spot(Cell(5, 22), &[mouth], true, &|c| open_side(m, c)).2 - 0.3).abs() < 1e-6, "held to 0.3 inside the box");
        let (x, _, s) = bush_spot(Cell(5, 22), &filler_boxes(m, &[mouth]), true, &|c| open_side(m, c));
        assert!((s - 1.).abs() < 1e-6 && x + CAVE_BUSH_REACH <= 5.5 + 1e-6, "full size, clear of the opening (6, 22): x {x} size {s}");
        let house = [2.5, 4.5, 20.5, 23.5];         // a box that holds no way: a building's, kept
        assert_eq!(filler_boxes(m, &[house]), vec![house]);
        // Outdoors a box over a way's mouth cell is a building's: Route 16's gatehouse, over its arrow warps' way out (21, 6), keeps holding it.
        let route16 = world.maps.iter().find(|m| m.id == "route16").expect("Route 16");
        assert!(mouth_cells(route16).contains(&Cell(21, 6)), "the gatehouse's way out");
        let gate = [19.68, 25.2, 3.0, 8.99];
        assert_eq!(filler_boxes(route16, &[gate]), vec![gate]);
    }

    /// BL-3283 on a map drawn from Let's Go scenery (BUG-4a8817d1, BUG-cc951acb, BUG-1c56079a): 0.20.5's import found no Let's Go building
    /// for Route 16's lower gate's east door (27, 13), the Safari Zone's way out (26, 30) and the Celadon Mansion's back door (30, 4)
    /// (`fit.no_building`) and left its fills off the building behind each, for the kit to draw; the kit drew its doors only on the maps it
    /// dresses, and the three were bare ground. Each entry has its row of the kit's door table and, D-1128, a frame of its body: the cells
    /// beside the doorway in its row and the row straight behind, off the Let's Go buildings' boxes. No filler stands in the door or its frame.
    #[test]
    fn a_doorless_entry_of_a_lets_go_map_gets_the_kits_door_in_a_frame() {
        let world = firered_native_prototype::World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        let indoor = |id: &str| world.maps.iter().find(|m| m.id == id).is_some_and(|m| m.indoor);
        let cells = |v: &[(i32, i32)]| v.iter().map(|&(x, z)| Cell(x, z)).collect::<Vec<_>>();
        // (map, the import's entry, the row's tile, the Let's Go boxes there (0.20.5's <map>_height.json), the frame)
        let cases: [(&str, [f32; 2], Cell, Vec<[f32; 4]>, Vec<Cell>); 3] = [
            // The doorway (27, 11) to (27, 14), walked into westward: the column behind it.
            ("route16", [27., 13.], Cell(27, 13), vec![[19.681, 25.199, 3.005, 8.995], [19.947, 23.672, 11.5, 14.5]],
             cells(&[(26, 11), (26, 12), (26, 13), (26, 14)])),
            // The doorway (24, 30) to (27, 30), walked into southward: the row's blocked cells either side, five each, and the row behind.
            ("safari_zone_center", [26., 30.], Cell(25, 30), vec![],
             (19..=23).chain(28..=32).map(|x| Cell(x, 30)).chain((19..=32).map(|x| Cell(x, 31))).collect()),
            // The doorway (29, 4) to (31, 4), walked into southward: two blocked cells either side, and the row behind with the doorway's own
            // blocked warps (29, 5) and (31, 5); Let's Go's mansion begins at 8.95.
            ("celadon", [30., 4.], Cell(30, 4), vec![[26.818, 33.183, 8.954, 11.804], [33.5, 41.45, 8.064, 11.064]],
             cells(&[(27, 4), (28, 4), (32, 4), (33, 4), (27, 5), (28, 5), (29, 5), (30, 5), (31, 5), (32, 5), (33, 5)])),
        ];
        for (id, entry, tile, boxes, want) in cases {
            let m = world.maps.iter().find(|m| m.id == id).unwrap_or_else(|| panic!("{id}"));
            let rows = doorless_rows(m, &indoor, &[entry]);
            assert_eq!(rows.iter().map(|d| d.cell).collect::<Vec<_>>(), vec![tile], "{id}: one row of the kit's door table");
            let frame = door_frame(m, &rows, &boxes);
            let (mut got, mut want) = (frame.clone(), want);
            got.sort_by_key(|c| (c.0, c.1));
            want.sort_by_key(|c| (c.0, c.1));
            assert_eq!(got, want, "{id}: the frame of {:?}", rows[0]);
            assert!(frame.len() < building_body(m, &rows[0]).len(), "{id}: the rest of the body is left to the fillers");
            // The fillers, the frame covering its cells (spawn_fillers' `bodies`), the area's model nothing: none in the door or the frame.
            let filled = fillers(m, &|x, z| if frame.contains(&Cell(x, z)) { 1. } else { 0. }, false, &[], false, 3);
            let door: Vec<Cell> = rows[0].span.iter().chain(rows[0].members.iter()).copied().collect();
            assert!(!filled.iter().any(|f| frame.contains(&f.0) || door.contains(&f.0)), "{id}: a filler in the door or its frame");
            // An entry with its Let's Go building (none listed): no kit door.
            assert!(doorless_rows(m, &indoor, &[]).is_empty());
        }
    }

    /// plain-blocks: on the Safari Zone's way out the import stands a low thing on every cell of the plain body but the four straight behind the doorway, and the game
    /// draws no 1.5 high block over those; the four stay the door's plain back, and a map whose import drew no fills keeps its whole frame.
    #[test]
    fn the_frame_stands_no_slab_where_the_import_drew_a_thing() {
        let world = firered_native_prototype::World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        let indoor = |id: &str| world.maps.iter().find(|m| m.id == id).is_some_and(|m| m.indoor);
        let m = world.maps.iter().find(|m| m.id == "safari_zone_center").unwrap();
        let rows = doorless_rows(m, &indoor, &[[26., 30.]]);
        let frame = door_frame(m, &rows, &[]);
        assert_eq!(frame.len(), 24);
        let drawn: Vec<(i32, i32)> = frame.iter().map(|c| (c.0, c.1)).filter(|&(x, z)| !((24..=27).contains(&x) && z == 31)).collect();
        let mut left = frame_without_drawn(frame.clone(), Some(&drawn));
        left.sort_by_key(|c| c.0);
        assert_eq!(left, (24..=27).map(|x| Cell(x, 31)).collect::<Vec<_>>(), "the door's own back stays a plain block");
        assert_eq!(frame_without_drawn(frame.clone(), None), frame, "an import with no fills list: the whole frame");
        assert_eq!(frame_without_drawn(frame.clone(), Some(&[])), frame, "no cell drawn: the whole frame");
    }

    /// BUG-17b513b8: since #1156 the rock beside a cave's exit is undergrowth at full size, kept clear of the opening, and its crown reached
    /// 0.2 into the cell one walks on in front of it (Seafoam Islands 1F (5, 21) and (7, 21), beside the way out (6, 21)): nine cells of the
    /// caves one walked through. It keeps clear of that cell too (`jamb_fronts`), moving back into the rock at full size; the opening stays empty.
    #[test]
    fn the_rock_beside_an_exit_keeps_its_crown_out_of_the_cell_in_front_of_it() {
        let world = firered_native_prototype::World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        let m = world.maps.iter().find(|m| m.id == "seafoam_islands_1f").expect("Seafoam Islands 1F");
        assert_eq!(jamb_fronts(m, Cell(6, 22), Cell(0, 1)), vec![Cell(7, 21), Cell(5, 21)]);
        let clear_of = |(x, z, s): (f32, f32, f32), c: Cell| {
            box_gap(x, z, &[c.0 as f32 - 0.5, c.0 as f32 + 0.5, c.1 as f32 - 0.5, c.1 as f32 + 0.5]) + 1e-5 >= CAVE_BUSH_REACH * s
        };
        let mouth = [3.84, 8.16, 18.62, 22.5];      // the mouth's drawn box (0.20.5's seafoam_islands_1f_height.json)
        for (jamb, front) in [(Cell(5, 22), Cell(5, 21)), (Cell(7, 22), Cell(7, 21))] {
            let spot = bush_spot(jamb, &filler_boxes(m, &[mouth]), true, &|c| open_side(m, c));
            assert!((spot.2 - 1.).abs() < 1e-6 && clear_of(spot, front) && clear_of(spot, Cell(6, 22)), "{jamb:?}: {spot:?}");
        }
        // The fault, kept as the proof: clear of the opening's square alone, the crown reaches into the cell in front.
        let spot = bush_spot(Cell(5, 22), &[[5.5, 6.5, 21.5, 22.5]], true, &|c| open_side(m, c));
        assert!(clear_of(spot, Cell(6, 22)) && !clear_of(spot, Cell(5, 21)), "{spot:?}");
        // Every exit of every cave, its mouth held by a box: the rock either side keeps its crown out of the opening and of the cell in front.
        let mut checked = 0;
        for m in world.maps.iter().filter(|m| is_cave(m)) {
            for w in kit_cave_ways(m) {
                let CaveWayKind::Mouth(step) = w.kind else { continue };
                let held = [w.cell.0 as f32 - 1.5, w.cell.0 as f32 + 1.5, w.cell.1 as f32 - 1.5, w.cell.1 as f32 + 1.5];
                for front in jamb_fronts(m, w.cell, step) {
                    let jamb = Cell(front.0 + step.0, front.1 + step.1);
                    let spot = bush_spot(jamb, &filler_boxes(m, &[held]), true, &|c| open_side(m, c));
                    assert!(clear_of(spot, front) && clear_of(spot, w.cell), "{} {jamb:?} in front of {front:?}: {spot:?}", m.id);
                    checked += 1;
                }
            }
        }
        assert!(checked >= 9, "{checked} jambs with a cell in front");
    }

    /// BUG-fba48c15 (12-15, the outdoor census on 0.20.5's files): 294 blocked cells outdoors drew nothing, their metatiles of no kind. Each is
    /// one now (tools/import_world.py KIND_ANCHORS): Route 17's lamp posts on its railing a fence, the Safari Zone's gate roof the block, a
    /// Fuchsia hedge pen and the edge of a Safari Zone big tree a round bush, a Mart's roof the block. And the rest the census found drawn over
    /// half with a side nothing shows (look|outdoor|gaps-left-after-1153): Viridian's, Lavender's and Saffron's walls, a Mart's sign, Celadon's hedge.
    #[test]
    fn the_outdoor_census_blocked_cells_have_a_kind() {
        let world = firered_native_prototype::World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        let map = |id: &str| world.maps.iter().find(|m| m.id == id).unwrap_or_else(|| panic!("{id}"));
        for (id, cell, want) in [
            ("route17", Cell(1, 1), "fence"),
            ("route17", Cell(15, 2), "fence"),
            ("safari_zone_center", Cell(25, 33), "stone"),
            ("safari_zone_center", Cell(1, 19), "fence"),
            ("safari_zone_center", Cell(2, 2), "round bush"),
            ("fuchsia", Cell(5, 7), "round bush"),
            ("fuchsia", Cell(11, 13), "stone"),
            // look|outdoor|gaps-left-after-1153: drawn over half with a side nothing shows (D-260's walls, where the game stands its filler).
            ("viridian", Cell(34, 7), "stone"),
            ("lavender", Cell(15, 6), "stone"),
            ("celadon", Cell(27, 4), "round bush"),
            ("fuchsia", Cell(9, 15), "stone"),
            ("safari_zone_west", Cell(18, 8), "round bush"),
            ("saffron_connection", Cell(28, 4), "stone"),
        ] {
            let m = map(id);
            assert_eq!(tile(m, cell.0, cell.1), b'X', "{id} {cell:?} blocks walking");
            let got = fillers(m, &|_, _| 0.0, false, &[], false, 3).into_iter().find(|c| c.0 == cell).map(|c| match c.1 {
                Filler::Fence { .. } => "fence",
                Filler::Stone => "stone",
                Filler::RoundBush => "round bush",
                Filler::Bush => "bush",
                Filler::Sign => "sign",
            });
            assert_eq!(got, Some(want), "{id} {cell:?} (metatile {:#x})", metatile(m, cell.0, cell.1));
        }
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
        let warp = |x, z, map: &str| firered_native_prototype::Warp { at: Cell(x, z), map: map.into(), to: Cell(x, z), source_index: 0, to_indoor: None };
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
            "bush_metatiles": [], "fence_metatiles": [], "stone_metatiles": [],
        });
        serde_json::from_value(json).expect("a made-up map")
    }

    /// The same made-up map as tools/test_world_gaps_report.py: the rule here and the report's agree.
    #[test]
    fn a_blocked_cell_nothing_shows_gets_what_blocks_it() {
        // Row 0: a tree block at x 0-1 (drawn from its anchor 0,0), a tree cell at x 3 whose anchor (2,0) is not a
        // tree, an open cell at x 2. Row 1: a blocked wall cell at x 0 (a stone is drawn), open elsewhere.
        let tree = 0x0e | 1 << 10;
        let mut m = map(&["XX.X", "X..."], vec![tree, tree, 1, tree, 0x50 | 1 << 10, 1, 1, 1]);
        m.stone_metatiles = vec![0x50];
        let none = |_: i32, _: i32| 0.;
        // D-703: FireRed draws a tree on every blocked tree tile: the kit tree stands over the block's middle and each of its blocked tree cells has its undergrowth, never a stone.
        assert_eq!(fillers(&m, &none, true, &[], false, 3), vec![(Cell(0, 0), Filler::Bush), (Cell(1, 0), Filler::Bush), (Cell(3, 0), Filler::Bush)]);
        // A Let's Go tree beside the block: no kit tree there, and nothing of the Let's Go tree counted here.
        let near = [Vec2::new(0.5, 0.5)];
        assert_eq!(fillers(&m, &none, true, &near, false, 3).iter().map(|f| f.0).collect::<Vec<_>>(), vec![Cell(0, 0), Cell(1, 0), Cell(3, 0)]);
        // On Let's Go ground a block's tree stands over its blocked cells only; a block of walkable tree tops has none.
        assert_eq!(tree_spot(&m, 0, 0, true), Some((0.5, 0.)), "two blocked tree cells in row 0");
        assert_eq!(tree_spot(&m, 0, 0, false), Some((0.5, 0.5)));
        let tops = map(&["..", "XX"], vec![tree, tree, tree, tree]);
        assert_eq!(tree_spot(&tops, 0, 0, true), Some((0.5, 1.)));
        // The area covers (3, 0) well enough: nothing to fill.
        let area = |x: i32, z: i32| if (x, z) == (3, 0) { 0.6 } else { 0. };
        assert_eq!(fillers(&m, &area, true, &[], false, 3), vec![(Cell(0, 0), Filler::Bush), (Cell(1, 0), Filler::Bush)]);
        // A map drawn by its own model (no kit pass): every blocked cell its model leaves bare.
        assert_eq!(fillers(&m, &none, false, &[], false, 3).len(), 4);
    }

    #[test]
    fn a_firered_signpost_nothing_else_draws_gets_the_games_signpost() {
        // Cells 0 and 1 are signposts; cell 2 has a sign event on a plain tile (a gym's statue), which is no post.
        let mut m = map(&["XXX"], vec![1, 1, 1]);
        m.behaviors = vec![firered_native_prototype::MB_SIGNPOST, firered_native_prototype::MB_SIGNPOST, 0];
        m.signs = (0..3).map(|x| firered_native_prototype::Sign { at: Cell(x, 0), lines: vec![], script: String::new(), facing: None }).collect();
        assert_eq!(bare_signposts(&m, &[], false, &[]), vec![Cell(0, 0), Cell(1, 0)], "covered by the model or not");
        assert_eq!(bare_signposts(&m, &[Cell(0, 0)], false, &[]), vec![Cell(1, 0)], "the model's own sign stands there");
        assert_eq!(bare_signposts(&m, &[], false, &[(Cell(1, 0), Filler::Sign)]), vec![Cell(0, 0)], "never two");
    }

    /// stills-8 (Fable read): signs stood on a raised dirt block. On Six Island and Seven Island's Trainer Tower, which the kit dresses,
    /// the signpost's cell is blocked (tile X) with MB_SIGNPOST and a sign event: `is_signpost` says so, so the kit stands no stone there
    /// (presentation.rs spawn_map_blocks) and the game's post stands on the ground. A blocked cell with MB_SIGNPOST and no sign event, or a
    /// sign event on a plain tile (a statue), is no post. (Routes 4, 6 and 8, also named by the read, are drawn on Let's Go's own ground,
    /// where no stone is stood on blocked cells: their pictures show the post on the grass; the read's lines there are misreads.)
    #[test]
    fn a_signpost_is_its_own_post_on_the_ground_not_a_block() {
        let world = firered_native_prototype::World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        for (id, at) in [("six_island", (9, 17)), ("seven_island_trainer_tower", (56, 8)), ("seven_island_trainer_tower", (50, 30))] {
            let m = world.map(id);
            let c = Cell(at.0, at.1);
            assert_eq!(m.tiles[c.1 as usize].as_bytes()[c.0 as usize], b'X', "{id} {c:?} is blocked");
            assert!(is_signpost(m, c), "{id} {c:?} is a signpost");
        }
        let mut m = map(&["XXX"], vec![1, 1, 1]);
        m.behaviors = vec![firered_native_prototype::MB_SIGNPOST, firered_native_prototype::MB_SIGNPOST, 0];
        m.signs = vec![firered_native_prototype::Sign { at: Cell(0, 0), lines: vec![], script: String::new(), facing: None }, firered_native_prototype::Sign { at: Cell(2, 0), lines: vec![], script: String::new(), facing: None }];
        assert_eq!((0..3).map(|x| is_signpost(&m, Cell(x, 0))).collect::<Vec<_>>(), [true, false, false], "a post, MB_SIGNPOST with no sign, a sign on a plain tile");
    }

    /// The stone the kit leaves off a signpost always leaves the game's post (the real path the kit takes, on every outdoor map of the
    /// game's world.json): every signpost no house, lab or sign prop covers is one `fillers` leaves bare and `bare_signposts` gives the
    /// post (spawn_fillers, Filler::Sign); and no building the kit draws behind a door (`building_body`, stone 1.5 high) takes a signpost in.
    #[test]
    fn every_signpost_the_kit_leaves_stone_off_gets_the_post_and_no_building_takes_one() {
        let world = firered_native_prototype::World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        let indoor = |id: &str| world.map(id).indoor;
        let mut posts = 0;
        for m in world.maps.iter().filter(|m| !m.indoor) {
            let filled = fillers(m, &|_, _| 0., true, &[], true, 1);
            let bare = bare_signposts(m, &[], true, &filled);
            for s in &m.signs {
                if is_signpost(m, s.at) && prop_at(m, s.at.0, s.at.1, &["house", "lab", "sign"]).is_none() {
                    let post = bare.contains(&s.at) || filled.iter().any(|(c, k)| *c == s.at && matches!(k, Filler::Sign));
                    assert!(post, "{} {:?}: a signpost the kit leaves stone off has no post", m.id, s.at);
                    posts += 1;
                }
            }
            for d in kit_doors(m, &indoor) {
                let body = building_body(m, &d);
                assert!(!body.iter().any(|c| is_signpost(m, *c)), "{}: the building behind the door at {:?} takes a signpost in", m.id, d.cell);
            }
        }
        assert!(posts > 0, "the game has signposts");
    }

    #[test]
    fn a_bush_beside_a_building_stays_clear_of_it() {
        // A house from x 4.5 to 9.7, z 4.35 to 7.9: the bush of cell (7, 4) behind it moves north a little and is smaller;
        // one far from it stands in its cell at full size.
        let house = [[4.5, 9.7, 4.35, 7.9]];
        let (x, z, s) = bush_spot(Cell(7, 4), &house, false, &|_| true);
        assert_eq!(x, 7.);
        assert!((z - 3.79).abs() < 1e-4, "{z}");
        assert!(z + BUSH_REACH * s <= 4.35 + 1e-4, "clear of the box: {z} {s}");
        assert_eq!(bush_spot(Cell(1, 1), &house, false, &|_| true), (1., 1., 1.));
        // Beside the box's east side.
        let (x, _, s) = bush_spot(Cell(10, 6), &house, false, &|_| true);
        assert!(x - BUSH_REACH * s >= 9.7 - 1e-4, "{x} {s}");
    }

    /// look|outdoor|gaps-left-after-1153: Saffron's tree cell (12, 15) under a building's box (z to 14.77) has its undergrowth
    /// moved south, onto the tree cell (12, 16) below it. The crown's spill cap is for a cell one walks on: toward a blocked
    /// cell the bush keeps its size, clear of the building, so the tree cell stays covered (the old rule made it 0.75).
    #[test]
    fn undergrowth_moved_toward_a_blocked_cell_keeps_its_size() {
        let building = [[11.25, 27.25, 9.25, 14.77]];
        let (x, z, s) = bush_spot(Cell(12, 15), &building, false, &|c| c != Cell(12, 16));
        assert_eq!(x, 12.);
        assert!((z - 15.3).abs() < 1e-4, "{z}");
        assert!(s > 0.9, "a tree below: no spill cap, {s}");
        assert!(z - BUSH_REACH * s >= 14.77 - 1e-4, "M1: clear of the building: {z} {s}");
        // Toward a cell one walks on it is held to SPILL past its cell, as before.
        let (_, z, s) = bush_spot(Cell(12, 15), &building, false, &|_| true);
        assert!(z + BUSH_REACH * s <= 15.5 + SPILL + 1e-4 && s < 0.8, "{z} {s}");
        // West, toward a blocked cell (Saffron (31, 46) beside its building's west wall at 31.27).
        let (x, _, s) = bush_spot(Cell(31, 46), &[[31.27, 37.73, 45.77, 50.36]], false, &|c| c != Cell(30, 46));
        assert!(x < 31. && s > 0.95 && x + BUSH_REACH * s <= 31.27 + 1e-4, "{x} {s}");
    }

    #[test]
    fn fence_cells_take_the_fence_along_their_run() {
        let fence = 0x284 | 1 << 10;
        let m = map(&["XXX", "..X", "..X"], vec![fence, fence, fence, 1, 1, fence, 1, 1, fence]);
        let f = fillers(&m, &|_, _| 0., false, &[], false, 3);
        assert_eq!(f[0], (Cell(0, 0), Filler::Fence { along_x: true }));
        assert_eq!(f.last().copied(), Some((Cell(2, 2), Filler::Fence { along_x: false })));
    }

    /// D-347 (SW-5, SW-10): what a cell shows never depends on where the player stands. For every pair of adjoining
    /// outdoor maps, the pieces drawn on the cells within the fill's reach of either map (both maps, the maps beside
    /// them, the border fill) are the same computed with either one as the current map: each map's ground and kit
    /// trees, and each fill cell's owner, tree, kind, place, height and jitter. Prints the count of differing pieces
    /// per pair; all must be zero. No window: the same rules presentation.rs draws from.
    /// RC-10 (BL-3140), the trees' test for people: for every pair of joined outdoor maps, the people of the two maps
    /// drawn from either one as the current map are the same people at the same cells (in one frame), each on its
    /// own map, none missing from the neighbour's side.
    #[test]
    fn every_border_shows_the_same_people_from_either_side() {
        use crate::presentation::{in_view, neighbourhood};
        let world = firered_native_prototype::World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        let data = firered_native_prototype::actors::Data::source();
        let mut pairs: Vec<(String, String)> = Vec::new();
        for m in world.maps.iter().filter(|m| !m.indoor) {
            for c in &m.connections {
                let pair = if m.id < c.map { (m.id.clone(), c.map.clone()) } else { (c.map.clone(), m.id.clone()) };
                if !world.map(&c.map).indoor && !pairs.contains(&pair) {
                    pairs.push(pair);
                }
            }
        }
        assert!(pairs.len() > 20, "the world data has its outdoor connections ({})", pairs.len());
        // The people an entering script may change are not drawn from outside with MAP SCENES on: counted.
        let changed: usize = world
            .maps
            .iter()
            .filter(|m| !m.indoor)
            .map(|m| m.npcs.iter().filter(|n| data.maps[&m.id].object_of(n).is_some_and(|o| data.maps[&m.id].changed_on_entry(o))).count())
            .sum();
        eprintln!("{changed} people of outdoor maps are not drawn from outside with MAP SCENES on (their map's entering script may change them)");
        // MAP SCENES off (the fixture, everyone), and on (no hide flag set).
        let all = |_: &str, _: &firered_native_prototype::Npc| true;
        let no_flags = |_: u16| false;
        let scenes = |map: &str, n: &firered_native_prototype::Npc| data.seen_from_outside(map, n, Some(&no_flags));
        for seen in [&all as &dyn Fn(&str, &firered_native_prototype::Npc) -> bool, &scenes] {
        let (mut differing, mut people) = (Vec::new(), 0);
        for (a, b) in &pairs {
            let (_, bo) = neighbourhood(&world, a, 1).into_iter().find(|(id, _)| id == b).unwrap();
            let (bx, bz) = (bo.x.round() as i32, bo.z.round() as i32);
            let of = |current: &str, shift: (i32, i32)| {
                let (maps, _) = in_view(&world, current);
                // The current map's own people that are not drawn from outside are left out of the comparison
                // (they appear on entering); the current map stands at the frame's corner.
                let mut v: Vec<Shown> = people_in_view(&world, current, &maps, seen)
                    .into_iter()
                    .filter(|p| p.map == *a || p.map == *b)
                    .filter(|p| p.map != current || world.map(current).npcs.iter().any(|n| (n.at.0, n.at.1) == p.at && n.graphics == p.graphics && seen(current, n)))
                    .map(|p| Shown { at: (p.at.0 + shift.0, p.at.1 + shift.1), ..p })
                    .collect();
                v.sort();
                v
            };
            let (from_a, from_b) = (of(a, (0, 0)), of(b, (bx, bz)));
            let own = world.map(a).npcs.iter().filter(|n| !n.invisible && seen(a, n)).count()
                + world.map(b).npcs.iter().filter(|n| !n.invisible && seen(b, n)).count();
            assert_eq!(from_a.len(), own, "{a} | {b}: from {a} not every person of the two maps that should be is drawn");
            people += own;
            if from_a != from_b {
                differing.push(format!("{a} | {b}: {:?} against {:?}", from_a, from_b));
            }
        }
        eprintln!("{} joined pairs, {people} people listed, {} pairs differ", pairs.len(), differing.len());
        assert!(differing.is_empty(), "{}", differing.join("\n"));
        }
    }

    #[test]
    fn every_border_shows_the_same_from_either_side() {
        use crate::presentation::{in_view, neighbourhood};
        use std::collections::BTreeSet;
        let world = firered_native_prototype::World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        const KINDS: usize = 3;
        // A height per map that tells the maps apart (the real ones come from the import; only whose it is matters).
        let height = |id: &str| id.bytes().fold(7u32, |h, b| h.wrapping_mul(31).wrapping_add(b as u32)) % 1000;
        type Piece = (i32, i32, &'static str, String, u32, usize);
        // Every piece the view from `current` draws, in `current`'s frame, keyed by the cell it stands on.
        let view = |current: &str| -> Vec<Piece> {
            let (maps, around) = in_view(&world, current);
            let drawn: Vec<String> = maps.iter().map(|(id, _)| id.clone()).collect();
            let mut out = Vec::new();
            for (id, o) in &maps {
                let m = world.map(id);
                let (ox, oz) = (o.x.round() as i32, o.z.round() as i32);
                for z in 0..m.height() as i32 {
                    for x in 0..m.width() as i32 {
                        out.push((ox + x, oz + z, "ground", id.clone(), height(id), 0));
                        if let Some((tx, tz)) = tree_spot(m, x, z, true) {
                            let (seed, kind) = kit_tree(x, z, KINDS);
                            let spot = format!("kit tree {kind} at {:.2},{:.2}", ox as f32 + tx, oz as f32 + tz);
                            out.push((ox + x, oz + z, "tree", spot, height(id), seed % 60));
                        }
                    }
                }
            }
            for f in border_cells(&world, &drawn, &around, &|_| false, KINDS) {
                let owner = around[f.owner].0.as_str();
                out.push((f.at.0, f.at.1, "fill", owner.to_string(), height(owner), 0));
                if let Some((seed, kind)) = f.tree {
                    out.push((f.at.0, f.at.1, "tree", format!("kit tree {kind} at {:.2},{:.2}", f.at.0 as f32 + 0.5, f.at.1 as f32 + 0.5), height(owner), seed % 60));
                }
            }
            out
        };
        let mut pairs: Vec<(String, String)> = Vec::new();
        for m in world.maps.iter().filter(|m| !m.indoor) {
            for c in &m.connections {
                let pair = if m.id < c.map { (m.id.clone(), c.map.clone()) } else { (c.map.clone(), m.id.clone()) };
                if !world.map(&c.map).indoor && !pairs.contains(&pair) {
                    pairs.push(pair);
                }
            }
        }
        assert!(pairs.len() > 20, "the world data has its outdoor connections ({})", pairs.len());
        let mut report = Vec::new();
        let mut total = 0;
        for (a, b) in &pairs {
            // B's corner in A's frame, and the cells both views must agree on: within the fill's reach of A or B.
            let (_, bo) = neighbourhood(&world, a, 1).into_iter().find(|(id, _)| id == b).unwrap();
            let (bx, bz) = (bo.x.round() as i32, bo.z.round() as i32);
            let (ma, mb) = (world.map(a), world.map(b));
            let near = |x: i32, z: i32, ox: i32, oz: i32, m: &Map| {
                let dx = (ox - x).max(x - (ox + m.width() as i32 - 1)).max(0);
                let dz = (oz - z).max(z - (oz + m.height() as i32 - 1)).max(0);
                dx.max(dz) <= FILL
            };
            let shared = |p: &Piece| near(p.0, p.1, 0, 0, ma) || near(p.0, p.1, bx, bz, mb);
            let from_a: BTreeSet<Piece> = view(a).into_iter().filter(|p| shared(p)).collect();
            let from_b: BTreeSet<Piece> = view(b)
                .into_iter()
                .map(|p| {
                    // B's frame to A's: cells move by B's corner, and so does a tree's spot in its name.
                    let p2 = (p.0 + bx, p.1 + bz, p.2, p.3.clone(), p.4, p.5);
                    if p.2 == "tree" {
                        let (head, at) = p.3.rsplit_once(" at ").unwrap();
                        let (tx, tz) = at.split_once(',').unwrap();
                        let (tx, tz): (f32, f32) = (tx.parse().unwrap(), tz.parse().unwrap());
                        (p2.0, p2.1, p2.2, format!("{head} at {:.2},{:.2}", tx + bx as f32, tz + bz as f32), p2.4, p2.5)
                    } else {
                        p2
                    }
                })
                .filter(|p| shared(p))
                .collect();
            let differ: Vec<&Piece> = from_a.symmetric_difference(&from_b).collect();
            total += differ.len();
            report.push(format!("{a} | {b}: {} differing of {} pieces", differ.len(), from_a.len().max(from_b.len())));
            if !differ.is_empty() {
                let only_a = from_a.difference(&from_b).take(4).collect::<Vec<_>>();
                let only_b = from_b.difference(&from_a).take(4).collect::<Vec<_>>();
                report.push(format!("    with {a} current only: {only_a:?}\n    with {b} current only: {only_b:?}"));
            }
        }
        // What it costs: the most maps drawn at once, standing on any outdoor map (two connections away, as before: in brackets).
        let most = world.maps.iter().filter(|m| !m.indoor && !m.connections.is_empty()).map(|m| (in_view(&world, &m.id).0.len(), neighbourhood(&world, &m.id, 2).len(), m.id.clone())).max().unwrap();
        println!("{}\nD-347: {total} differing pieces over {} pairs of adjoining outdoor maps; at most {} maps drawn at once ({}: {} by connections alone)", report.join("\n"), pairs.len(), most.0, most.2, most.1);
        assert_eq!(total, 0, "pieces that change with the current map:\n{}", report.join("\n"));
    }

    #[test]
    fn an_edge_quad_is_at_a_ledge_runs_end_or_where_a_walked_cell_meets_a_blocked_one() {
        // Route 1's row 20 (south ledges, 0x3b): XXLL.LLLL..LLL; rows 19 and 21 plain ground.
        let mut m = map(&["..............", "XXLL.LLLL..LLL", ".............."], vec![1; 42]);
        let row: Vec<u16> = m.tiles[1].bytes().map(|c| if c == b'L' { MB_JUMP_SOUTH } else { 0 }).collect();
        m.behaviors = [vec![0; 14], row, vec![0; 14]].concat();
        let s = 0.125;
        // columns here: the run 5..8 ends at x 8 against the way round at x 9, row 1 stands for Route 1's row 20 (z 1)
        assert!(edge_quad(&m, 8.4375, 1.0625, s), "the ledge cell at its run's end");
        assert!(edge_quad(&m, 8.5625, 1.0625, s), "the walked side");
        assert!(!edge_quad(&m, 8.6875, 1.0625, s), "the second quad in");
        assert!(!edge_quad(&m, 9.0625, 1.0625, s));
        assert!(!edge_quad(&m, 8.0625, 1.4375, s), "the jump edge is the ledge rule's");
        assert!(!edge_quad(&m, 8.0625, 0.5625, s), "the back of the ledge");
        assert!(!edge_quad(&m, 7.5625, 1.0625, s), "between two cells of one run");
        assert!(!edge_quad(&m, 1.5625, 1.0625, s), "a run's end against X is not a walked side");
    }

    #[test]
    fn the_ledge_side_of_a_runs_end_is_one_column_of_quads_beside_the_way_round() {
        let mut m = map(&["..............", "XXLL.LLLL..LLL", ".............."], vec![1; 42]);
        let row: Vec<u16> = m.tiles[1].bytes().map(|c| if c == b'L' { MB_JUMP_SOUTH } else { 0 }).collect();
        m.behaviors = [vec![0; 14], row, vec![0; 14]].concat();
        let s = 0.125;
        assert!(ledge_end_side(&m, 8.4375, 1.0625, s), "the ledge cell at its run's end, a row from the top");
        assert!(ledge_end_side(&m, 8.4375, 0.8125, s), "the same column higher up");
        assert!(!ledge_end_side(&m, 8.5625, 1.0625, s), "the walked side is the way round's ground");
        assert!(!ledge_end_side(&m, 8.3125, 1.0625, s), "the second quad in");
        assert!(!ledge_end_side(&m, 8.4375, 1.4375, s), "the jump edge is the ledge rule's");
        assert!(!ledge_end_side(&m, 7.5625, 1.0625, s), "between two cells of one run");
        assert!(!ledge_end_side(&m, 1.5625, 1.0625, s), "a run's end against X is not a way round");
    }

    #[test]
    fn a_walked_cell_s_last_quad_against_a_blocked_cell_is_an_edge_but_not_against_water_or_on_the_blocked_side() {
        let s = 0.25;
        let m = map(&["...", ".X.", "..."], vec![1; 9]);
        assert!(edge_quad(&m, 1.0, 0.375, s), "the walked cell above the X, its last quad");
        assert!(!edge_quad(&m, 1.0, 0.125, s), "one quad further in");
        assert!(!edge_quad(&m, 1.0, 0.625, s), "the blocked side is cell_is_face's");
        let w = map(&["...", ".W.", "..."], vec![1; 9]);
        assert!(!edge_quad(&w, 1.0, 0.375, s), "water borders are the shore's");
    }

    #[test]
    fn a_ledge_rows_face_ends_square_at_its_last_cell_and_the_gap_beside_it_is_ground() {
        // Row 1: ledges at cells 1, 2 and 5, 6 (jumped south) with a two-cell gap (3, 4); row 2 is the ground below.
        let mut m = map(&["XXXXXXXX", "XLL..LLX", "........"], vec![1; 24]);
        for x in [1usize, 2, 5, 6] {
            m.behaviors[8 + x] = MB_JUMP_SOUTH;
        }
        let step = 0.25;
        // The gap's quad beside the run's end (cell 3, its first column) was a face by `edge_quad` kind (a); with the end switched off it is ground.
        assert!(edge_quad(&m, 2.625, 1.0, step), "kind (a) alone calls it an edge");
        assert!(!edge_quad_with(&m, 2.625, 1.0, step, false), "with ledge ends off the gap is ground");
        // The ledge side stays the run's end wall, and says which way the gap is.
        assert_eq!(ledge_end_dir(&m, 2.375, 0.875, step), Some(Cell(1, 0)));
        assert_eq!(ledge_end_dir(&m, 1.0, 0.875, step), None, "a quad inside the run has no end");
        // Its corners on the gap side are read one quad inward; the others as they are.
        let d = ledge_end_dir(&m, 2.375, 0.875, step);
        assert_eq!(on_end_edge(d, 2.0, 1.0, 2.5, 0.75), Some(Cell(1, 0)));
        assert_eq!(on_end_edge(d, 2.0, 1.0, 2.25, 0.75), None);
    }

    #[test]
    fn a_ledge_run_ends_square_on_a_map_drawn_by_firereds_cells_too() {
        // ledge-ends-torn: Route 1's gap (two cells with a ramp) beside a run: on a `walked_ground` map the end still reads its corners one quad inward.
        let mut m = map(&["XXXXXXXX", "XLL..LLX", "........"], vec![1; 24]);
        for x in [1usize, 2, 5, 6] {
            m.behaviors[8 + x] = MB_JUMP_SOUTH;
        }
        let step = 0.25;
        assert_eq!(ledge_end_dir_drawn(&m, &[], 2.375, 0.875, step), Some(Cell(1, 0)), "the end faces the gap on a walked-ground map");
        assert_eq!(ledge_end_dir_drawn(&m, &[], 1.0, 0.875, step), None, "a quad inside the run has no end");
    }

    #[test]
    fn a_ledge_run_ends_square_beside_a_blocked_cell_nothing_covers() {
        // Route 1 by (10,6): the run ends against blocked cells of bare lawn, where the ramp tore its end into wedges. A covered blocked cell hides the end as before.
        let mut m = map(&["XXXXXX", "XXLLXX", "......"], vec![1; 18]);
        for x in [2usize, 3] {
            m.behaviors[6 + x] = MB_JUMP_SOUTH;
        }
        let step = 0.25;
        let (west, east) = ((1.625, 0.875), (3.375, 0.875));
        let cover = |v: f32| vec![v; 18];
        assert_eq!(ledge_end_dir_drawn(&m, &cover(0.0), west.0, west.1, step), Some(Cell(-1, 0)));
        assert_eq!(ledge_end_dir_drawn(&m, &cover(0.0), east.0, east.1, step), Some(Cell(1, 0)));
        assert_eq!(ledge_end_dir_drawn(&m, &cover(0.9), west.0, west.1, step), None);
        assert_eq!(ledge_end_dir_drawn(&m, &[], west.0, west.1, step), None, "a map with no cover told keeps the old rule");
    }

    #[test]
    fn a_ledge_s_drop_face_is_the_quads_either_side_of_its_jump_edge_from_the_cells_not_from_the_rise() {
        // Row 0: a ledge of two cells (1 and 2) jumped south, the cells at both ends (0 and 3) not ledges; row 1 is the ground below it.
        let mut m = map(&["XLLX", "...."], vec![1; 8]);
        m.behaviors = vec![0, MB_JUMP_SOUTH, MB_JUMP_SOUTH, 0, 0, 0, 0, 0];
        let step = 0.25;
        // The jump edge is z = 0.5; quads of a quarter tile have their centres at 0.375 (in the ledge cell) and 0.625 (in the cell below).
        // Both end cells of the run (x 1 and x 2) have their face on either side of the edge.
        for x in [1.0f32, 1.125, 1.875, 2.0, 2.375] {
            assert_eq!(ledge_face_quad(&m, x, 0.375, step), Some(true), "in the cell, x {x}");
            assert_eq!(ledge_face_quad(&m, x, 0.625, step), Some(true), "below the edge, x {x}");
            assert_eq!(ledge_face_quad(&m, x, 0.125, step), Some(false), "the cell's level top, x {x}");
            assert_eq!(ledge_face_quad(&m, x, 0.875, step), None, "the foot below the face, x {x}");
        }
        // The cells beyond the run's ends (x 0 and x 3) are not ledge cells: nothing there is a face from the cells; the rise rule is the caller's.
        assert_eq!(ledge_face_quad(&m, 0.375, 0.375, step), None);
        assert_eq!(ledge_face_quad(&m, 0.375, 0.625, step), None);
        assert_eq!(ledge_face_quad(&m, 2.625, 0.375, step), None);
        assert_eq!(ledge_face_quad(&m, 2.625, 0.625, step), None);
        // A ledge jumped north (0x3a) has its face at the cell's top border (z = 0.5 for the cell at z = 1).
        let mut n = map(&["....", "XLLX"], vec![1; 8]);
        n.behaviors = vec![0, 0, 0, 0, 0, 0x3a, 0x3a, 0];
        assert_eq!(ledge_face_quad(&n, 1.0, 0.625, step), Some(true), "in the cell");
        assert_eq!(ledge_face_quad(&n, 1.0, 0.375, step), Some(true), "above the edge");
        assert_eq!(ledge_face_quad(&n, 1.0, 0.875, step), Some(false), "the cell's level top");
    }

    #[test]
    fn the_ground_drawing_gives_the_foot_side_of_a_jump_edge_the_face_too_and_every_l_cell_of_the_world_jumps() {
        // The function spawn_ground_rows asks (ground_quad_ledge_face), not ledge_face_quad alone: the quad below the edge is in a plain cell.
        let mut m = map(&["XLLX", "...."], vec![1; 8]);
        m.behaviors = vec![0, MB_JUMP_SOUTH, MB_JUMP_SOUTH, 0, 0, 0, 0, 0];
        let step = 0.25;
        assert_eq!(ground_quad_ledge_face(&m, &Default::default(), true, 1.0, 0.625, step), Some(true), "the foot side, in a '.' cell");
        assert_eq!(ground_quad_ledge_face(&m, &Default::default(), true, 1.0, 0.375, step), Some(true), "the ledge side");
        assert_eq!(ground_quad_ledge_face(&m, &Default::default(), true, 1.0, 0.875, step), None, "the foot below the face is the caller's rule");
        assert_eq!(ground_quad_ledge_face(&m, &Default::default(), false, 1.0, 0.625, step), None, "a ground file that does not say walked_ground keeps the quad's own rise");
        assert_eq!(ground_quad_ledge_face(&m, &Default::default(), true, -1.0, 0.375, step), None, "outside the map");
        // Every L cell of FireRed's real maps has a jump behaviour, so ledge_face_quad's named stop is never reached by the game's data.
        let world = firered_native_prototype::World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        for map in &world.maps {
            for (z, row) in map.tiles.iter().enumerate() {
                for (x, t) in row.bytes().enumerate() {
                    assert!(t != b'L' || ledge_drop(map, x as i32, z as i32).is_some(), "{} ({x}, {z})", map.id);
                }
            }
        }
    }

    #[test]
    fn a_ledge_cell_a_lets_go_cliff_piece_covers_draws_no_face_of_the_games_own() {
        // BUG-247379e8: Let's Go's own cliff piece is the cliff on a covered ledge cell; the game's cliff-picture face over it drew a flat tan top.
        let mut m = map(&[".", "L", "."], vec![1; 3]);
        m.behaviors = vec![0, MB_JUMP_SOUTH, 0];
        let step = 0.25;
        let covered: std::collections::HashSet<(i32, i32)> = [(0, 1)].into_iter().collect();
        assert_eq!(ground_quad_ledge_face(&m, &covered, true, 0.0, 1.375, step), Some(false), "the jump edge's quad in the covered cell");
        assert_eq!(ground_quad_ledge_face(&m, &covered, true, 0.0, 1.625, step), Some(false), "the foot-side quad of the same edge");
        assert_eq!(ground_quad_ledge_face(&m, &Default::default(), true, 0.0, 1.375, step), Some(true), "an uncovered ledge keeps today's face");
        assert_eq!(ground_quad_ledge_face(&m, &Default::default(), true, 0.0, 1.625, step), Some(true), "its foot side too");
    }

    #[test]
    fn a_covered_ledges_quads_are_set_back_behind_the_piece_and_no_other_quad_is() {
        // BUG-247379e8, Route 10 (3,65): the face quads of a covered ledge tied with Let's Go's piece lying on the same step; they are set back.
        let mut m = map(&[".", "L", "."], vec![1; 3]);
        m.behaviors = vec![0, MB_JUMP_SOUTH, 0];
        let step = 0.25;
        let covered: std::collections::HashSet<(i32, i32)> = [(0, 1)].into_iter().collect();
        assert_eq!(ledge_quad_set_back(&m, &covered, true, 0.0, 1.375, step), LEDGE_SET_BACK, "the jump edge's quad in the covered cell");
        assert_eq!(ledge_quad_set_back(&m, &covered, true, 0.0, 1.625, step), LEDGE_SET_BACK, "the foot-side quad of the same edge");
        assert_eq!(ledge_quad_set_back(&m, &Default::default(), true, 0.0, 1.375, step), 0., "an uncovered ledge: its own face, not set back");
        assert_eq!(ledge_quad_set_back(&m, &covered, true, 0.0, 1.875, step), 0., "the foot below the face is ordinary ground");
        assert_eq!(ledge_quad_set_back(&m, &covered, false, 0.0, 1.375, step), 0., "a ground file that does not say walked_ground");
        assert!(LEDGE_SET_BACK > 0.0 && LEDGE_SET_BACK < 0.25);
    }

    #[test]
    #[should_panic(expected = "has no jump behaviour")]
    fn an_l_cell_that_does_not_jump_stops_with_a_named_error() {
        let m = map(&["L."], vec![1; 2]);
        ledge_face_quad(&m, 0.0, 0.0, 0.25);
    }

    #[test]
    fn a_lip_sample_reads_the_cell_it_lies_in() {
        let south = LedgeRun { row: 11, from: 3, to: 11, drop: Cell(0, 1) };
        assert_eq!(run_cell_at(&south, 3.0), (3, 11));
        assert_eq!(run_cell_at(&south, 3.49), (3, 11));
        assert_eq!(run_cell_at(&south, 3.51), (4, 11));
        assert_eq!(run_cell_at(&south, 2.6), (3, 11));
        let east = LedgeRun { row: 15, from: 4, to: 6, drop: Cell(1, 0) };
        assert_eq!(run_cell_at(&east, 5.0), (15, 5));
    }

    #[test]
    fn a_ring_square_that_climbs_a_bank_is_not_drawn_and_the_hole_is() {
        // Saffron Connection (0,17): one hole sample at the foot of a bank; the ring sample beside it climbs from -0.5 to 2.72
        let holes = [false, true, false];
        let mut fill = hole_fill(&holes, 3, 1);
        flat_ring(&mut fill, &holes, 3, &|i, _| if i == 0 { 3.22 } else if i == 1 { 1.0 } else { 0.1 });
        assert_eq!(fill, vec![false, true, true]);
    }

    #[test]
    fn a_walked_hole_quad_never_climbs_a_bank() {
        // Saffron Connection (2,18): the sample beside the bank climbs from 0.0 to 2.2
        assert_eq!(walked_hole_heights([0.0, 0.0, 2.0, 2.2]), [0.0; 4]);
        assert_eq!(walked_hole_heights([-0.5, -0.5, -0.3, -0.3]), [-0.5, -0.5, -0.3, -0.3], "a gentle square stays as it is");
    }

    #[test]
    fn ledge_runs_and_hole_fill() {
        let mut m = map(&["XLLX.L"], vec![1; 6]);
        m.behaviors = vec![0, MB_JUMP_SOUTH, MB_JUMP_SOUTH, 0, 0, MB_JUMP_SOUTH];
        let south = Cell(0, 1);
        assert_eq!(ledge_runs(&m), vec![LedgeRun { row: 0, from: 1, to: 2, drop: south }, LedgeRun { row: 0, from: 5, to: 5, drop: south }]);
        // A ledge jumped east is a run of its own, along its column.
        m.behaviors[5] = MB_JUMP_SOUTH - 3;
        assert_eq!(ledge_runs(&m), vec![LedgeRun { row: 0, from: 1, to: 2, drop: south }, LedgeRun { row: 5, from: 0, to: 0, drop: Cell(1, 0) }]);
        // One hole in a 3x3 grid fills itself and every sample round it.
        let mut holes = vec![false; 9];
        holes[0] = true;
        assert_eq!(hole_fill(&holes, 3, 3), vec![true, true, false, true, true, false, false, false, false]);
    }
}

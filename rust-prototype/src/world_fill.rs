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
/// their places (presentation.rs in_view). The current map's people, and the people of every drawn bordering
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
    // Only a map that borders the player's own stands its people: the joins laid end to end put far maps over near ones.
    let borders = super::presentation::neighbourhood(world, current, 1);
    for (id, o) in maps {
        let m = world.map(id);
        if id != current && (m.indoor || !borders.iter().any(|(near, _)| near == id)) {
            continue;
        }
        for n in m.npcs.iter().filter(|n| !n.invisible && (id == current || seen(id, n))) {
            out.push(Shown { map: id.clone(), at: (o.x.round() as i32 + n.at.0, o.z.round() as i32 + n.at.1), local_id: n.local_id, graphics: n.graphics.clone() });
        }
    }
    out
}


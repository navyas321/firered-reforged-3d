//! Where FireRed's furniture stands, by its metatiles: what a thing rests on, the healing machine's place.

use crate::{Cell, Map, Warp, LANE};
use std::collections::{HashMap, HashSet};
use std::sync::OnceLock;
use crate::floor_geom::{Rect, Side};
use crate::cell_kinds::*;
use crate::stair_lanes::*;
use crate::open_sky::*;

/// Back walls: the height today's rooms and the indoor camera use for the first two rows; every other wall is
/// cut low so the camera always sees the player (RC-7).
pub const WALL_HIGH: f32 = 2.8;

pub const WALL_LOW: f32 = 0.55;

/// RC-11g: the wall's foot, a ledge filling each cell of the foot row that holds no piece: a quarter of the wall.
pub const LEDGE: f32 = WALL_HIGH / 4.;

/// A piece is drawn this far inside its cells' edge, so two pieces side by side read as two.
pub const INSET: f32 = 0.04;

/// The room entry of a map, when it is one the builder makes (not one whose pieces are only chosen yet).
pub fn room(map: &Map) -> Option<&'static Room> {
    rooms().rooms.iter().find(|r| r.map == map.source && r.status.is_empty())
}

/// The lower cell of FireRed's blue cabinet (the Fan Club's and the Day Cares' tileset); the tile over it is the cabinet's top, never wall.
pub(crate) const CABINET_FOOT_TILE: u16 = 0x2e9;

pub const WALKED: &str = "walked ";

#[derive(Clone, Debug)]
pub struct WallBox {
    pub rect: Rect,
    pub height: f32,
}

/// RC-11j made whole: the scale on a piece's own width and depth that keeps it within `want_w` x `want_d`: each axis squeezed as far as it
/// must be, never stretched (height is never scaled).
pub fn squeeze(want_w: f32, want_d: f32, own_w: f32, own_d: f32) -> [f32; 2] {
    [(want_w / own_w.max(0.01)).min(1.), (want_d / own_d.max(0.01)).min(1.)]
}

/// A door of a room (0.17.2, C5): where it stands in its wall row and the mat before it.
#[derive(Clone, Debug, PartialEq)]
pub struct Door {
    /// The door's cells in its wall row (the run of an opening, or a doorway's frame and its way through).
    pub row: Vec<Cell>,
    /// The mat's cells on the floor inside: one for each cell of the door.
    pub mat: Vec<Cell>,
    /// The way from the door into the room (south from a door in the back wall, north from one in the near wall).
    pub toward: Cell,
    /// A way through set in a doorway's frame: one cell wide in a frame of three whose other cells are wall.
    pub framed: bool,
}

#[derive(Clone, Debug, Default)]
pub struct Plan {
    pub floor: Vec<Cell>,
    pub walls: Vec<WallBox>,
    pub pieces: Vec<Piece>,
    /// The cells of the ways out in the near wall (FireRed's black gap below an exit mat): no wall there.
    pub openings: Vec<Cell>,
    /// RC-16: one mat per doorway: the cells of the room's row next to each run of opening cells.
    pub door_mats: Vec<Vec<Cell>>,
    /// 0.17.2 (C5): every door of the room: the cells of the door in its wall row (an opening's run, or a doorway's frame with its way
    /// through) and its mat on the floor inside: as wide as the door, never under a wall. `door_mats` holds the same mats.
    pub doors: Vec<Door>,
    /// The cells of the wall row the doors above stand in (a way through drawn as a door has no mat of its own on them).
    pub door_cells: Vec<Cell>,
    /// The doors among `doors` made for a passage through a thick wall (the rule after the 0.17.2 C5 loop in `plan`): their wall-row cells.
    pub passage_doors: Vec<Cell>,
    /// The S.S. Anne's dead warps: a warp whose cell is wall with no open cell beside it, so nothing walks through it. It shows no marker (no door, no mat).
    pub dead_warps: Vec<Cell>,
    /// Floor cells whose behaviour the player must see (spin arrows, stop pads, warp pads): drawn with FireRed's own
    /// picture of the cell until Let's Go has a part for them.
    pub marked: Vec<Cell>,
    /// RC-27: the cells of a pool (Misty's gym): water below the walkways, no floor on them.
    pub water: Vec<Cell>,
    /// Invisible walls (Koga's maze in the Fuchsia Gym): cells FireRed blocks and draws as floor. The room draws its floor there and
    /// nothing on it: no piece, no wall; the map's own collision blocks the step (rooms-fuchsia-gym-invisible-walls).
    pub unseen: Vec<Cell>,
    /// Fixture cells whose metatile has no row in the kind table (FA-5).
    pub missing: Vec<(Cell, u16)>,
    /// Cells of a kind not named yet (FA-11).
    pub unclear: Vec<Cell>,
}

impl Plan {
    /// A stairwell is open under a way-down stairs piece (`plan`). When the room does not draw that piece (the importer left it out, RC-19:
    /// no flight fits FireRed's cells) nothing stands in the well, so its cells keep the room's own floor: a left-out piece never leaves a
    /// hole.
    pub fn close_undrawn_stairwells(&mut self, drawn: impl Fn(&str) -> bool) {
        let shut: Vec<Cell> = self
            .pieces
            .iter()
            .filter(|p| p.stairs.is_some_and(|(up, _)| !up) && !drawn(&p.kind))
            .flat_map(|p| p.cells.iter().copied())
            .filter(|c| !self.floor.contains(c))
            .collect();
        self.floor.extend(shut);
    }

    /// FA-5, FA-11: a room with a fixture of no row or an unclear one is not built.
    pub fn complete(&self) -> bool {
        self.missing.is_empty() && self.unclear.is_empty()
    }
}

/// Ways between floors drawn as a piece with an entry side: stairs, and a Pokemon Center's escalators.
pub(crate) const STAIRS: [&str; 5] = ["stairs", "stairs up", "stairs down", "escalator up", "escalator down"];

/// The kinds that react only from the south side (TV, wireless monitor, records machine): they face south
/// (FA-7; research/furniture-facts.md finding 4).
pub(crate) const SOUTH_ONLY: [&str; 3] = ["TV", "wireless monitor", "records machine"];

/// BL-3269, BL-3277: what a thing lying on a piece rests on is the piece's own surface where the thing is, not the top of the
/// box round all of it (a desk's lamp, a machine's back panel are higher than the plain top). The importer measures each piece's
/// top over a grid in the piece's own frame (made facing south: `u` from its left to its right as one faces it, `v` from its back to
/// its front), in metres, and writes it as `tops`; `rest` is the level most of the piece's top lies at.
#[derive(Clone, Debug, PartialEq)]
pub struct Tops {
    pub nx: usize,
    pub nz: usize,
    /// Row by row from the back (v = 0) to the front (v = 1), each row from the left (u = 0) to the right.
    pub h: Vec<f32>,
}

impl Tops {
    /// The `tops` of a piece in rooms.json: {"nx": n, "nz": n, "h": [..]}; None when absent or malformed (an import from before).
    pub fn from_json(v: &serde_json::Value) -> Option<Tops> {
        let (nx, nz) = (v["nx"].as_u64()? as usize, v["nz"].as_u64()? as usize);
        let h: Vec<f32> = v["h"].as_array()?.iter().map(|x| x.as_f64().map(|f| f as f32)).collect::<Option<_>>()?;
        (nx > 0 && nz > 0 && h.len() == nx * nz).then_some(Tops { nx, nz, h })
    }
    /// The top at (`u`, `v`), each 0 to 1 over the piece's box (clamped), blended between the grid's samples.
    pub fn at(&self, u: f32, v: f32) -> f32 {
        let fx = (u.clamp(0., 1.) * self.nx as f32 - 0.5).clamp(0., (self.nx - 1) as f32);
        let fz = (v.clamp(0., 1.) * self.nz as f32 - 0.5).clamp(0., (self.nz - 1) as f32);
        let (x0, z0) = (fx.floor() as usize, fz.floor() as usize);
        let (x1, z1) = ((x0 + 1).min(self.nx - 1), (z0 + 1).min(self.nz - 1));
        let (tx, tz) = (fx - x0 as f32, fz - z0 as f32);
        let g = |x: usize, z: usize| self.h[z * self.nx + x];
        (g(x0, z0) * (1. - tx) + g(x1, z0) * tx) * (1. - tz) + (g(x0, z1) * (1. - tx) + g(x1, z1) * tx) * tz
    }
}

/// Where the point `at` (map x, z) lies on a piece whose box is `rect` and whose front is `front`: (u, v) of `Tops`. The piece is turned
/// by its side (`Side::yaw`) from the frame it is made in, so its left to right runs along (fz, -fx) and its back to front along (fx, fz).
pub fn piece_uv(rect: &Rect, front: Side, at: [f32; 2]) -> (f32, f32) {
    let f = front.step();
    let (fx, fz) = (f.0 as f32, f.1 as f32);
    let [w, d] = rect.size();
    let [cx, cz] = rect.centre();
    let (dx, dz) = (at[0] - cx, at[1] - cz);
    let (ex, ez) = (fz.abs() * w + fx.abs() * d, fx.abs() * w + fz.abs() * d);
    (0.5 + (dx * fz - dz * fx) / ex.max(1e-3), 0.5 + (dx * fx + dz * fz) / ez.max(1e-3))
}

/// Every cell of a room a player leaves it by: its warps that fire (D-1106, `Map::fires`; the lane's own excepted) and its lift's doors,
/// FireRed's dynamic warps (`Map::dynamic_warps`, the cells `SetDynamicWarp` sends on: a lift has no warp of its own). A warp event that
/// does not fire (where the Mansion's holes land, the Game Corner's (11, 13), Lance's room's way in, the Hall of Fame's) is only where a
/// warp arrives: FireRed draws plain floor there, and it is no way out, so nothing marks it.
pub fn ways_out(map: &Map) -> Vec<Cell> {
    map.warps.iter().filter(|w| w.source_index != LANE && map.fires(w)).map(|w| w.at).chain(map.dynamic_warps.iter().copied()).collect()
}

/// `ways_out` on the map as it shipped (`Map::fires_as_shipped`): the ways out the room's plan marks, whatever a script's `setmetatile` made of a
/// warp's cell since (the Game Corner's stairs, hidden until the poster's switch, are still the room's stairs).
pub(crate) fn ways_out_as_shipped(map: &Map) -> Vec<Cell> {
    map.warps.iter().filter(|w| w.source_index != LANE && map.fires_as_shipped(w)).map(|w| w.at).chain(map.dynamic_warps.iter().copied()).collect()
}

/// D-563: whether the way out at `c` of room `m` shows a FireRed marker in its plan `p` (`steps`: `stair_steps(m, p)`): it lies in an opening,
/// a door or on a mat, on a cell the room marks, on a stairs step, in the hole of a broken wall (`is_broken_wall`: the hole is drawn), or
/// beside an opening or a stairs piece. The ONE rule of the plan's way-out loop (a way out it finds bare gets its door or mat), the census
/// test and the playtest's map tour (`warps_without_marker`). Until 12-14 the census and the tour each had a copy: the census took a way
/// rooms.json marks `bare` as shown although nothing was drawn on it, the tour asked the outdoor question (`is_broken_wall_warp`) of a
/// room's own cell, so the census said 0 while the tour filed the two Cerulean houses (BUG-df379293, BUG-af14a580).
pub fn shows_marker(m: &Map, p: &Plan, steps: &[(Cell, bool)], c: Cell) -> bool {
    let near = |list: &[Cell]| list.iter().any(|o| (o.0 - c.0).abs() + (o.1 - c.1).abs() <= 1);
    is_broken_wall(m, c)
        || p.openings.contains(&c)
        || p.door_cells.contains(&c)
        || p.door_mats.iter().any(|mat| mat.contains(&c))
        || p.doors.iter().any(|d| d.row.contains(&c) || d.mat.contains(&c))
        || p.marked.contains(&c)
        || steps.iter().any(|(s, _)| *s == c)
        || near(&p.openings)
        || p.pieces.iter().any(|q| STAIRS.contains(&q.kind.as_str()) && near(&q.cells))
}

/// D-563: the ways out of a room (`ways_out`: its warps that fire, D-1106; a dead warp of the S.S. ANNE, which nothing reaches, is none)
/// that show no FireRed marker (`shows_marker`): None when the room is not built (its plan is not complete), else the cells of the warps
/// with nothing drawn. The census test and the playtest's map tour share this one rule (the owner, 2026-12-07: "the warp point missing
/// door ... make sure the playtest catches it").
pub fn warps_without_marker(m: &Map) -> Option<Vec<Cell>> {
    if !m.indoor || ways_out(m).is_empty() {
        return Some(Vec::new());
    }
    let p = plan(m);
    if !p.complete() {
        return None;
    }
    let steps = stair_steps(m, &p);
    Some(ways_out(m).into_iter().filter(|c| !p.dead_warps.contains(c) && !shows_marker(m, &p, &steps, *c)).collect())
}

/// The height of a solid cell's top in a room drawn as FireRed's blocks (a low cutaway block of `BLOCK_HIGH` and its 0.08 thick cap at
/// 0.03 above it, presentation.rs): what a thing lying on a counter or a machine of such a room rests on.
pub const BLOCK_HIGH: f32 = 0.55;

pub const BLOCK_TOP: f32 = BLOCK_HIGH + 0.03 + 0.04;

/// BL-3184: the height of a table's top in a room that is not built (a thing lying on a table there rests this high), in cells: a
/// real table's, 0.75 m.
pub const SURFACE_H: f32 = 0.75;

/// The width a seated Pokemon is fitted to: a Fan Club armchair's own, as measured (seel-in-armchair; only those two sit on seats).
pub const SEAT_W: f32 = 0.871;

/// BL-3269, BL-3277: how far above its resting surface a thing's bottom stands: a hair, so it never sinks in. A thing on the floor keeps
/// the people's lift (0.025, the height every person and thing stands above the ground).
pub fn thing_lift(rest: f32) -> f32 {
    if rest > 0. { 0.004 } else { 0.025 }
}

/// The piece of furniture standing on cell `c` (a table, a counter, a machine), if any: what a thing placed there rests on.
pub fn surface_at(plan: &Plan, c: Cell) -> Option<&Piece> {
    plan.pieces.iter().find(|p| p.class == Class::Piece && p.cells.contains(&c))
}

/// What a thing FireRed places on cell `c` rests on: the piece of furniture standing there, or the seat one stands on there
/// (a walked chair is a cushion, which `surface_at` passes over: the Fan Club's SEEL stood on the floor inside its chair).
pub fn rest_under(plan: &Plan, c: Cell) -> Option<&Piece> {
    surface_at(plan, c).or_else(|| plan.pieces.iter().find(|p| p.stand && p.cells.contains(&c)))
}

/// D-1122: what a doll at `c` rests on, and the cell it is drawn on: the piece standing on its cell, or, for a doll in the wall row, the piece
/// standing against that wall on the cell below. FireRed draws that piece's top in the wall row, where the doll sits (LORELEI's PIDGEOT and
/// FEAROW on her bookshelf); in three dimensions the row is wall and the piece stands on the cell below it (FA-6), so the doll is drawn there.
pub fn doll_rest(plan: &Plan, c: Cell) -> Option<(&Piece, Cell)> {
    if let Some(p) = surface_at(plan, c) {
        return Some((p, c));
    }
    let below = Cell(c.0, c.1 + 1);
    surface_at(plan, below).filter(|p| p.against_wall && p.front == Side::South).map(|p| (p, below))
}

/// Whether a piece of `kind` covers cell `c` or a cell beside it (above, below, left or right).
pub fn has_beside(plan: &Plan, kind: &str, c: Cell) -> bool {
    plan.pieces.iter().any(|p| p.kind == kind && p.cells.iter().any(|q| (q.0 - c.0).abs() + (q.1 - c.1).abs() <= 1))
}

/// Whether cell `c` of room `m` is the hole of a broken wall (`broken_wall` draws it; its marker is the broken wall itself): a way out of
/// the room's row in rooms.json lists as `bare` (RC-27: a way through with no door and no doormat). FireRed has one: the house of Cerulean
/// Team Rocket burgled, CeruleanCity_House2, whose back wall FireRed draws broken (its own tileset, gTileset_BurgledHouse) round the warp
/// at (4, 1), where its sign CeruleanCity_House2_EventScript_WallHole says "TEAM ROCKET left a way out!" (the census test
/// `the_broken_wall_is_where_firered_draws_it` holds the row to those). Until 12-14 (#532) the hole was named by hand as
/// CeruleanCity_House1 (3, 1), the BADGE GUY's house, whose back way is FireRed's plain doorway: that house drew a hole and the burgled
/// house a whole wall (BUG-af14a580, BUG-df379293).
pub fn is_broken_wall(m: &Map, c: Cell) -> bool {
    rooms().rooms.iter().any(|r| r.map == m.source && r.bare.contains(&c))
}

/// How high the hole's three cells stand, left to right as the room shows them, in metres: the left side high, the middle rubble to the knee, the
/// right side lower. The room (`broken_wall`) and the outside (presentation.rs, the doorway of the hole's warp) draw the same.
pub const BROKEN_WALL_HEIGHTS: [f32; 3] = [1.6, 0.3, 1.0];

/// Whether the warp at `c` of `m` leads into the hole of a broken wall (`is_broken_wall`, the burgled house's back): a hole, not a door.
pub fn is_broken_wall_warp(world: &crate::World, m: &Map, c: Cell) -> bool {
    m.warps.iter().any(|w| w.at == c && is_broken_wall(world.map(&w.map), w.to))
}

/// The back wall, broken open round the hole's warp cell `at` (in the wall's foot row, the wall's top row behind it): the doorway's frame
/// and its door give way to a ragged gap three cells wide (the left side of it stands high, the middle is rubble to the knee, the right
/// side stands lower), and the cell of the warp is floor the player walks out over.
pub(crate) fn broken_wall(out: &mut Plan, at: Cell) {
    let (x, z) = (at.0 as f32, at.1 as f32);
    // The wall cells of the hole's three columns, from the ring outside the map's edge to the foot row.
    let hole = |r: &Rect| r.lo[0] > x - 1.6 && r.hi[0] < x + 1.6 && r.lo[1] > z - 2.6 && r.lo[1] < z + 0.4;
    out.walls.retain(|b| !hole(&b.rect));
    for (k, height) in BROKEN_WALL_HEIGHTS.into_iter().enumerate() {
        let column = at.0 - 1 + k as i32;
        out.walls.push(WallBox { rect: Rect::of_cell(Cell(column, at.1 - 1)), height });
        // The frame cells at the sides stay blocked (FireRed's doorway cells beside the warp); the middle one, the warp's, is open floor.
        if column != at.0 {
            out.walls.push(WallBox { rect: Rect::of_cell(Cell(column, at.1)), height: height.min(LEDGE) });
        }
    }
    out.door_cells.retain(|c| *c != at);
    out.door_mats.retain(|m| m != &vec![Cell(at.0, at.1 + 1)]);
    out.doors.retain(|d| d.row != vec![at]);
    if !out.floor.contains(&at) {
        out.floor.push(at);
    }
}

/// The cells a FireRed stairs warp at `at` with behaviour `b` leads onto (pokefirered include/constants/metatile_behaviors.h 82-87).
/// A stair warp is directional: src/field_control_avatar.c IsDirectionalStairWarpMetatileBehavior takes MB_UP_LEFT_STAIR_WARP (0x6D) and
/// MB_DOWN_LEFT_STAIR_WARP (0x6F) only while the player walks west, MB_UP_RIGHT_STAIR_WARP (0x6C) and MB_DOWN_RIGHT_STAIR_WARP (0x6E) only while
/// he walks east, so its flight is the cell west (x - 1) or east (x + 1) of the warp (src/field_fadetransition.c 866-890 moves him that way
/// onto it). An escalator warp (MB_UP_ESCALATOR 0x6A, MB_DOWN_ESCALATOR 0x6B; src/field_effect.c StartEscalatorWarp) is taken by stepping on it
/// from any side: its escalator is the cell beside it. Any other behaviour: none.
pub fn stairs_warp_leads_onto(at: Cell, b: u16) -> Vec<Cell> {
    match b {
        0x6C | 0x6E => vec![Cell(at.0 + 1, at.1)],
        0x6D | 0x6F => vec![Cell(at.0 - 1, at.1)],
        0x6A | 0x6B => vec![Cell(at.0, at.1 - 1), Cell(at.0 + 1, at.1), Cell(at.0, at.1 + 1), Cell(at.0 - 1, at.1)],
        _ => Vec::new(),
    }
}

/// The FireRed stairs warps that decide a stairs piece standing on `cells`: each warp whose own way (`stairs_warp_leads_onto`) leads onto
/// one of them. The one rule `plan` and `stair_steps` share (both on the piece's own cells).
pub fn stairs_warps_of<'a>(map: &'a Map, cells: &[Cell]) -> Vec<&'a Warp> {
    map.warps.iter().filter(|w| w.source_index != LANE && stairs_warp_leads_onto(w.at, map.shipped_behavior(w.at)).iter().any(|c| cells.contains(c))).collect()
}

/// `plan` stops with a named error only for a stairs whose FireRed warps say both up and down (no room of FireRed's has one: the census test
/// runs `plan` over every indoor map); a stairs with no such warp is set dressing.
/// room-low-blocks (b): the foot-row cells that lie in a whole straight run: a maximal run of `foot` cells along a row that is bounded at both
/// ends by a wall cell that is not itself a foot cell (the corner), with no doorway among them. `cells` are the cells considered.
pub(crate) fn whole_foot_runs(cells: &[Cell], foot: &dyn Fn(Cell) -> bool, band: &dyn Fn(Cell) -> bool, opening: &dyn Fn(Cell) -> bool, in_bounds: &dyn Fn(Cell) -> bool) -> HashSet<Cell> {
    let mut out = HashSet::new();
    let feet: HashSet<Cell> = cells.iter().copied().filter(|c| band(*c) && foot(*c)).collect();
    for &c in &feet {
        if feet.contains(&Cell(c.0 - 1, c.1)) {
            continue;
        }
        let mut run = vec![c];
        while feet.contains(&Cell(run.last().unwrap().0 + 1, c.1)) {
            run.push(Cell(run.last().unwrap().0 + 1, c.1));
        }
        let (before, after) = (Cell(c.0 - 1, c.1), Cell(run.last().unwrap().0 + 1, c.1));
        let end = |e: Cell| in_bounds(e) && band(e) && !foot(e) && !opening(e);
        if run.len() >= 2 && end(before) && end(after) && !run.iter().any(|r| opening(*r)) {
            out.extend(run);
        }
    }
    out
}

/// Which way a walked chair faces (walkable-furniture): toward the table or desk beside it, else south (its back at the cell's far edge).
pub(crate) fn seat_front(kind: &str, c: Cell, table: &dyn Fn(Cell) -> bool) -> Side {
    let sides = [Side::East, Side::West, Side::South, Side::North];
    match kind {
        "walked chair" | "armchair" => sides.into_iter().find(|s| table(c.offset(s.step()))).unwrap_or(Side::South),
        _ => Side::South,
    }
}

pub fn plan(map: &Map) -> Plan {
    let k = kinds();
    let w = map.width() as i32;
    let h = map.height() as i32;
    let cells: Vec<Cell> = (0..h).flat_map(|z| (0..w).map(move |x| Cell(x, z))).collect();
    let mut kind_of: HashMap<Cell, CellKind> = cells.iter().map(|&c| (c, cell_kind(map, c))).collect();
    let released = rooms().rooms.iter().any(|r| r.map == map.source && r.released && !r.turned);
    // (turned or not, what a release shipped keeps its plan, RC-24)
    let shipped = rooms().rooms.iter().any(|r| r.map == map.source && r.released);
    // ROOMS row 18: the ends of a row of windows are part of that window: one long window, not a tall frame at each side (a released room keeps its plan).
    if !shipped {
        let is = |k: &HashMap<Cell, CellKind>, c: Cell, n: &str| matches!(k.get(&c), Some(CellKind::Kind(s)) if s == n);
        let ends: Vec<Cell> = cells.iter().copied().filter(|&c| is(&kind_of, c, "window end") && [Cell(1, 0), Cell(-1, 0)].iter().any(|&d| is(&kind_of, c.offset(d), "window"))).collect();
        for c in ends {
            kind_of.insert(c, CellKind::Kind("window".to_string()));
        }
    }
    let name = |c: Cell| match kind_of.get(&c) {
        Some(CellKind::Kind(s)) => Some(s.as_str()),
        _ => None,
    };
    let class = |c: Cell| name(c).and_then(|n| k.kinds.get(n)).map(|i| i.class);
    let mut out = Plan::default();
    for &c in &cells {
        match &kind_of[&c] {
            CellKind::Missing(m) => out.missing.push((c, *m)),
            CellKind::Kind(n) if class(c) == Some(Class::Unclear) || !k.kinds.contains_key(n) => out.unclear.push(c),
            _ => {}
        }
    }
    let blocked = |c: Cell| !map.shipped_walkable(c);
    // Stairs climbed from the side: a stairs (its cells of one stairs kind, side by side) with a directional stair warp on or beside it
    // (MB_UP_RIGHT_STAIR_WARP 0x6C, MB_UP_LEFT 0x6D, MB_DOWN_RIGHT 0x6E, MB_DOWN_LEFT 0x6F: metatile_behaviors.h 84-87). FireRed takes
    // the LEFT warps walking west and the RIGHT ones walking east (field_control_avatar.c IsDirectionalStairWarpMetatileBehavior 924-942),
    // so the steps are the stairs' cells on that side of the warp: (group, warp cell, the steps' side as -1 west or 1 east). The stairs'
    // blocked cells in the warp's column or behind it (the picture's corner over the landing on the Trainer Tower's floors, the
    // stairwell's side by the Game Corner's) are no step: `stair_off`, wall, drawn as the room's wall is.
    let side_stairs: Vec<(HashSet<Cell>, Cell, i32)> = {
        let mut seen: HashSet<Cell> = HashSet::new();
        let mut out = Vec::new();
        for &c in &cells {
            let Some(n) = name(c).filter(|n| STAIRS.contains(n)) else { continue };
            if !seen.insert(c) {
                continue;
            }
            let mut group = vec![c];
            let mut i = 0;
            while i < group.len() {
                for d in [Cell(1, 0), Cell(-1, 0), Cell(0, 1), Cell(0, -1)] {
                    let o = group[i].offset(d);
                    if name(o) == Some(n) && seen.insert(o) {
                        group.push(o);
                    }
                }
                i += 1;
            }
            let group: HashSet<Cell> = group.into_iter().collect();
            let side = map.warps.iter().filter(|w| w.source_index != LANE).find_map(|w| {
                let dx = match map.shipped_behavior(w.at) {
                    0x6D | 0x6F => -1,
                    0x6C | 0x6E => 1,
                    _ => return None,
                };
                let touches = group.contains(&w.at) || group.iter().any(|g| (g.0 - w.at.0).abs() + (g.1 - w.at.1).abs() == 1);
                let steps = group.iter().any(|g| blocked(*g) && (g.0 - w.at.0) * dx > 0);
                (touches && steps).then_some((w.at, dx))
            });
            if let Some((at, dx)) = side {
                out.push((group, at, dx));
            }
        }
        out
    };
    let stair_off: HashSet<Cell> =
        side_stairs.iter().flat_map(|(g, at, dx)| g.iter().copied().filter(move |c| blocked(*c) && (c.0 - at.0) * dx <= 0)).collect();
    // underpass-black-blocks (BUG-9e90ece7): the Underground Path's lamps are part of its back wall's foot, and hang on it: a lamp in an open cell broke the
    // wall's run into low blocks with the wall's picture dark on top, and as a niche between high blocks it was hidden from a camera turned along the tunnel.
    let tunnel = map.source.starts_with("UndergroundPath_");
    let lamp = |c: Cell| tunnel && name(c) == Some("lamp");
    // The wall mass before tops: outside the map, void and wall cells, things hung on the wall, a blocked doorway, a side stairs' cells
    // that are no step.
    let wall_mass = |c: Cell| {
        !map.in_bounds(c)
            || stair_off.contains(&c)
            || lamp(c)
            || name(c) == Some("exit opening")
            // FireRed's collision decides wall or floor, not the metatile's picture: one metatile of the Power Plant (its cave-floor
            // MB_CAVE cells are all fixtures) is open in one place and blocked in another (0x2a2: 123 open, 20 blocked). A cell the
            // table calls wall or void is wall mass only where FireRed blocks it; one it calls floor is wall mass where FireRed blocks it.
            || (matches!(name(c), Some("void" | "wall" | "floor")) && blocked(c))
            // 0.20.0 (the Sevii harbours): a quay's pier is walkable, but FireRed blocks the cells of its rails and posts (One Island's
            // harbour (6,4)): a pier cell it blocks is the rail's wall mass, as a blocked floor is. The water under a pier's end (the pier
            // kind's 0x2ac..0x2af are MB_OCEAN_WATER) is the sea's, not a rail: water, below.
            || (name(c) == Some("pier") && blocked(c) && !map.water(c))
            || class(c) == Some(Class::Wall)
            || (name(c) == Some("doorway") && blocked(c))
            // RC-28: a mat's blocked half (the S.S. ANNE's 3F corridor has its red mat at the map's edge with the frame on the
            // edge cell: FireRed blocks it) is the wall it stands in.
            || (name(c) == Some("exit mat") && blocked(c))
    };
    // 0.19.0 (the Cerulean Center's notch, owner 12-05: "odd wall"): an open cell in the wall's row that no one can step on (`sealed`) is
    // the wall FireRed draws there (every Pokemon Center's metatile 0x2D3 at (1,0): the wall with the plant's leaves over it).
    let sealed_wall = |c: Cell| !wall_mass(c) && sealed(map, c) && wall_mass(Cell(c.0, c.1 - 1));
    let base_band = |c: Cell| wall_mass(c) || sealed_wall(c);
    // FireRed draws a tall piece's top in the wall row above it (finding 1); in three dimensions that cell is
    // wall and the piece stands on its own cell (FA-6).
    // (A cell under the wall's foot row is in the room, not a top: its north is that foot.)
    let base_foot = |c: Cell| base_band(c) && map.in_bounds(Cell(c.0, c.1 - 1)) && base_band(Cell(c.0, c.1 - 1)) && !base_band(Cell(c.0, c.1 + 1));
    // BUG-dc1a0a5f (day-care-bench-broken): pieces two cells tall stacked down a column (the Day Cares' and the Fan Club's plants, top, pot, top, pot) are each
    // whole: the upper tile of the first is no piece's top drawn in the wall above, however a wall cell stands over it (it drew as a low block, a "counter").
    let stacked = |c: Cell| (0..2).all(|k| {
        let (a, b) = (Cell(c.0, c.1 + k), Cell(c.0, c.1 + k + 2));
        map.in_bounds(b) && blocked(b) && metatile(map, a) == metatile(map, b)
    }) && metatile(map, c) != metatile(map, Cell(c.0, c.1 + 1));
    // ROOMS row 22 (the Condominiums' 3F): a wall across a room with tall pieces and hung things along it. A thing FireRed hangs there is wall, so a tall piece
    // whose upper cell runs blocked to one along its row stands against that wall too, though floor lies north of it (a released room keeps its plan).
    let on_partition = |c: Cell| {
        [1, -1].iter().any(|&step| (1..w).map(|k| Cell(c.0 + k * step, c.1)).take_while(|&d| map.in_bounds(d) && blocked(d)).any(|d| class(d) == Some(Class::Wall)))
    };
    let top = |c: Cell| {
        let below = Cell(c.0, c.1 + 1);
        let above = Cell(c.0, c.1 - 1);
        // (0.18.0: a top is a blocked cell: the Hideout's spin arrows are open cells of one kind in two rows under a wall.)
        blocked(c)
            && !stacked(c)
            // (FiveIsland's orange units stand under the wall: their upper row is the unit, not a top drawn on the wall)
            && name(c) != Some("conveyor unit")
            && name(c).is_some_and(|n| name(below) == Some(n) && matches!(class(c), Some(Class::Piece | Class::Structure)))
            // S5: a stairs cell beside a warp is a step of the flight, never a top.
            && !(map.source.starts_with("SSAnne_") && name(c).is_some_and(|n| STAIRS.contains(&n)) && map.warps.iter().any(|w| w.source_index != LANE && (w.at.0 - c.0).abs() + (w.at.1 - c.1).abs() <= 1))
            && (base_band(above) || (!shipped && class(below) == Some(Class::Piece) && map.in_bounds(above) && !blocked(above) && on_partition(c)))
            // lavender-cabinets (BUG-88264516): a cabinet's upper cell is the cabinet, whatever wall stands over it (Lavender's volunteer house
            // (11, 4), under a partition's end, stood as a brown block).
            && metatile(map, below) != ("secondary/fan_club_daycare".to_owned(), CABINET_FOOT_TILE)
            && !base_foot(Cell(c.0, c.1 - 1))
    };
    let band = |c: Cell| base_band(c) || top(c);
    // RC-11g: the back wall is one plane at the far edge of its foot row (the row between the wall above and the
    // room below); a foot-row cell that holds no piece is the wall's foot, a ledge as deep as the cell.
    // room-partition-ends (BUG-046d69a9): a wall going north to south (wall above, floor on both sides) is no wall's foot: its last cell stands as high as the rest.
    let upright = |c: Cell| !band(Cell(c.0 - 1, c.1)) && !band(Cell(c.0 + 1, c.1));
    let foot = |c: Cell| {
        let (n, s) = (Cell(c.0, c.1 - 1), Cell(c.0, c.1 + 1));
        band(c) && map.in_bounds(n) && band(n) && map.in_bounds(s) && !band(s) && !(upright(c) && upright(n))
    };
    // RC-14, RC-7: the back and side walls stand full height; only the near wall (a wall with the room on its
    // north side) is cut low.
    // A wall with any of the room north of it in its column is in front (the near wall, and the wall outside the
    // map below it): cut low. Back and side walls have no room north of them.
    // S2' (SSANNE-whole-fix, D-587): the near wall stays cut low whatever its thickness (the camera stands south of the player: a full-height mass
    // would hide him); a mass of wall is solid, not a pen: `drawn_walls` draws the top of a cell with no room beside it.
    let height = |c: Cell| {
        if (0..c.1.min(h)).any(|z| map.in_bounds(Cell(c.0, z)) && !band(Cell(c.0, z))) { WALL_LOW } else { WALL_HIGH }
    };
    // room-low-blocks (b): a foot row's run of ledge cells that runs whole from one wall to the next with no piece, no doorway and no room cell in it
    // (the League rooms, the Trainer Tower, the tunnel) is a straight wall: it stands forward as the wall it is, no ledge is left. A run with a piece or
    // a gap in it keeps its flat wall and its ledge.
    let roof = room(map).is_some_and(|r| r.roof);
    // underpass-black-blocks: the stairs end the tunnel's back wall and do not break its run.
    let stairs_end = |c: Cell| tunnel && name(c).is_some_and(|n| STAIRS.contains(&n));
    let straight: HashSet<Cell> = whole_foot_runs(&cells, &foot, &|c| band(c) || stairs_end(c), &|c| name(c) == Some("exit opening"), &|c| map.in_bounds(c));
    for &c in &cells {
        if !band(c) {
            continue;
        }
        if name(c) == Some("exit opening") {
            out.openings.push(c);
            continue;
        }
        let h = if foot(c) && !straight.contains(&c) { LEDGE } else { height(c) };
        let h = if roof { WALL_LOW } else { h };
        out.walls.push(WallBox { rect: Rect::of_cell(c), height: h });
    }
    // RC-16: one mat per doorway, across the row inside its opening.
    let mut runs: Vec<Vec<Cell>> = Vec::new();
    for &o in &out.openings {
        match runs.iter_mut().find(|r| r.iter().any(|c| (c.0 - o.0).abs() + (c.1 - o.1).abs() == 1)) {
            Some(r) => r.push(o),
            None => runs.push(vec![o]),
        }
    }
    for run in runs {
        let beside: Vec<Cell> = run
            .iter()
            .flat_map(|o| [Cell(0, -1), Cell(0, 1), Cell(-1, 0), Cell(1, 0)].map(|d| o.offset(d)))
            .filter(|c| map.in_bounds(*c) && !band(*c))
            .collect();
        // RC-15: the mat covers every cell of its doorway: the cells beside the opening, as many as the opening is wide
        // (Red's 1F has three opening cells and two warp events, and FireRed draws its mat on all three).
        let mut cells: Vec<Cell> = Vec::new();
        for c in beside {
            if !cells.contains(&c) {
                cells.push(c);
            }
        }
        if !cells.is_empty() {
            let toward = [Cell(0, 1), Cell(0, -1), Cell(1, 0), Cell(-1, 0)].into_iter().find(|d| run.iter().any(|o| cells.contains(&o.offset(*d)))).unwrap_or(Cell(0, 1));
            out.doors.push(Door { row: run.clone(), mat: cells.clone(), toward, framed: false });
            out.door_mats.push(cells);
        }
    }
    // The room's edge where the map ends: a wall just outside it all round (RC-14: the side walls meet the back
    // wall with no gap, also where the map's last column is wall or a drawn top).
    let mut ring: Vec<Cell> = Vec::new();
    for &c in &cells {
        for d in [Cell(1, 0), Cell(-1, 0), Cell(0, 1), Cell(0, -1)] {
            let o = c.offset(d);
            if !map.in_bounds(o) && !ring.contains(&o) {
                ring.push(o);
                out.walls.push(WallBox { rect: Rect::of_cell(o), height: height(o) });
            }
        }
    }
    // The room's entrance (RC-11n): the middle of its ways out (the cells beside its openings, else its warps).
    let ways: Vec<Cell> = if out.door_mats.is_empty() { map.warps.iter().filter(|w| w.source_index != LANE).map(|w| w.at).collect() } else { out.door_mats.iter().flatten().copied().collect() };
    let entrance = if ways.is_empty() {
        [w as f32 / 2., h as f32]
    } else {
        [ways.iter().map(|c| c.0 as f32).sum::<f32>() / ways.len() as f32, ways.iter().map(|c| c.1 as f32).sum::<f32>() / ways.len() as f32]
    };
    // The way the stair at a cell goes by where its nearest warp leads (the floors in the two map names), none when no warp is beside it
    // or two are as near; a stair's cells that go different ways are two pieces (the Condominiums' up and down side by side).
    let stair_dir = |c: Cell| -> Option<bool> {
        let near: Vec<(i32, &Warp)> = map.warps.iter().filter(|w| w.source_index != LANE).map(|w| ((w.at.0 - c.0).abs() + (w.at.1 - c.1).abs(), w)).filter(|(d, _)| *d <= 1).collect();
        let best = near.iter().map(|(d, _)| *d).min()?;
        let mut nearest = near.iter().filter(|(d, _)| *d == best);
        let (_, w) = nearest.next()?;
        if nearest.next().is_some() {
            return None;
        }
        let (here, there) = (floor_of(&map.source)?, floor_of(&w.map)?);
        (here != there).then_some(there > here)
    };
    // Pieces: touching cells of one kind (4-connected), the wall's included for things hung on it.
    let mut seen: HashSet<Cell> = HashSet::new();
    for &c in &cells {
        let Some(n) = name(c) else { continue };
        let Some(info) = k.kinds.get(n) else { continue };
        let hung = info.class == Class::Wall || lamp(c);
        let stairs = STAIRS.contains(&n);
        if info.class == Class::Cushion && info.stand && !band(c) {
            // RC-15a: a flat cushion on its own cell; one walks over it.
            let r = Rect::of_cell(c);
            let rect = Rect { lo: [r.lo[0] + INSET * 2., r.lo[1] + INSET * 2.], hi: [r.hi[0] - INSET * 2., r.hi[1] - INSET * 2.] };
            // walkable-furniture: a walked chair faces the table beside it.
            let front = seat_front(n, c, &|o| map.in_bounds(o) && matches!(name(o), Some("table" | "desk")));
            out.pieces.push(Piece { kind: n.to_string(), class: Class::Cushion, cells: vec![c], rect, front, stand: true, against_wall: false, group: None, stairs: None });
            continue;
        }
        // (a cushion nobody stands on is a thing stood behind: one piece per group of its cells)
        if seen.contains(&c) || !(hung || stairs || matches!(info.class, Class::Piece | Class::Cover) || info.class == Class::Cushion && !info.stand) || (!hung && band(c)) {
            continue;
        }
        let mut group = vec![c];
        seen.insert(c);
        let mut i = 0;
        while i < group.len() {
            let g = group[i];
            for d in [Cell(1, 0), Cell(-1, 0), Cell(0, 1), Cell(0, -1)] {
                let o = g.offset(d);
                if !seen.contains(&o) && name(o) == Some(n) && (hung || !band(o)) && (!stairs || stair_dir(g).zip(stair_dir(o)).map_or(true, |(a, b)| a == b)) {
                    seen.insert(o);
                    group.push(o);
                }
            }
            i += 1;
        }
        group.sort_by_key(|c| (c.1, c.0));
        let inside = |c: Cell| map.in_bounds(c) && !band(c);
        if hung {
            // ssanne-3f-doors: a foot run that stands forward as the wall it is (`straight`) has its face on the cells' own room side: a thing hung there
            // goes on that face, never on the plane above a ledge that is not drawn (the S.S. Anne 3F's portholes stood inside the wall).
            out.pieces.push(hung_piece(n, group, &inside, &|c| foot(c) && !straight.contains(&c), &|c| map.in_bounds(c) && band(c)));
            continue;
        }
        // The cells it stands on: the blocked ones, and the open ones where one stands on it (FA-8). The open
        // cells of stairs are their landing: floor. An escalator is all the cells of its metatiles: the cell one steps on to be
        // carried (its warp, MB_UP_ESCALATOR 0x6A / MB_DOWN_ESCALATOR 0x6B, a walkable cell) is part of it, not a landing.
        // (a released room keeps its plan as shipped, RC-24: no rule changes it, unless the table has the escalator made by rule, its shipped piece let go)
        let kept = rooms().rooms.iter().any(|r| r.map == map.source && r.released) && !rooms().made.iter().any(|(m, k)| *m == map.source && *k == n);
        let escalator = n.starts_with("escalator") && !kept;
        let all_feet: Vec<Cell> = group.iter().copied().filter(|&c| blocked(c) || info.stand || escalator || n.starts_with(WALKED) || info.class == Class::Cushion).collect();
        if all_feet.is_empty() {
            continue;
        }
        // RC-11: a piece whose cells are not a rectangle (a Center's counter round the nurse) is drawn as its
        // rectangles, each a piece of its kind, so nothing stands over the open cells inside its outline.
        let parts = if info.class == Class::Piece && !stairs { rectangles(&all_feet) } else { vec![all_feet.clone()] };
        let whole = (parts.len() > 1).then(|| {
            // The group's box takes in the tops FireRed draws in the wall row above it (a Center's counter is 7 x 3).
            let tops: Vec<Cell> = all_feet.iter().map(|c| Cell(c.0, c.1 - 1)).filter(|t| top(*t) && name(*t) == Some(n)).collect();
            let box_cells: Vec<Cell> = all_feet.iter().chain(tops.iter()).copied().collect();
            let (x0, x1) = (box_cells.iter().map(|c| c.0).min().unwrap(), box_cells.iter().map(|c| c.0).max().unwrap());
            let (z0, z1) = (box_cells.iter().map(|c| c.1).min().unwrap(), box_cells.iter().map(|c| c.1).max().unwrap());
            Rect { lo: [x0 as f32 - 0.5 + INSET, z0 as f32 - 0.5 + INSET], hi: [x1 as f32 + 0.5 - INSET, z1 as f32 + 0.5 - INSET] }
        });
        for (k, feet) in parts.into_iter().enumerate() {
            let (x0, x1) = (feet.iter().map(|c| c.0).min().unwrap(), feet.iter().map(|c| c.0).max().unwrap());
            let (z0, z1) = (feet.iter().map(|c| c.1).min().unwrap(), feet.iter().map(|c| c.1).max().unwrap());
            // Stairs and floor coverings are laid exactly on their cells.
            let inset = if stairs || info.class == Class::Cover { 0. } else { INSET };
            let rect = Rect {
                lo: [x0 as f32 - 0.5 + inset, z0 as f32 - 0.5 + inset],
                hi: [x1 as f32 + 0.5 - inset, z1 as f32 + 0.5 - inset],
            };
            // (A sealed cell drawn as wall turns no piece: the pieces face as they did before it was wall, review of #771: the Centers' plant,
            // the Cinnabar Lab's machine and the Hideout B4F's plant keep their sides.)
            let edge = |d: Side| feet.iter().any(|&c| !feet.contains(&c.offset(d.step())) && band(c.offset(d.step())) && !sealed_wall(c.offset(d.step())));
            // RC-11n: a piece faces the player's side and is never turned to fit. Against a wall: away from it.
            // Free-standing: toward the cell FireRed has the player use it from (the kinds read only from below face
            // south); where FireRed gives no facing, toward the room's entrance.
            // FireRed's own event on the piece: the player faces it to use it, so the piece faces back.
            let event = map.signs.iter().filter(|s| feet.contains(&s.at)).find_map(|s| match s.facing.as_deref() {
                Some("north") => Some(Side::South),
                Some("south") => Some(Side::North),
                Some("east") => Some(Side::West),
                Some("west") => Some(Side::East),
                _ => None,
            });
            let front = if edge(Side::North) {
                Side::South
            } else if edge(Side::West) {
                Side::East
            } else if edge(Side::East) {
                Side::West
            } else if let Some(side) = event {
                side
            } else if SOUTH_ONLY.contains(&n) {
                // The kinds FireRed reads only from below, kept for pieces with no event of their own.
                Side::South
            } else {
                toward(&feet, entrance)
            };
            // RC-11n, RC-19: a long thin piece faces across its run, never along it (a booth counter along a wall faces the
            // room, not the wall's end): the side of its long edge that is room.
            let (run_w, run_d) = (x1 - x0 + 1, z1 - z0 + 1);
            let room_on = |d: Side| feet.iter().all(|&c| inside(c.offset(d.step())));
            // (a room the newest release shipped keeps its plan as shipped, RC-24)
            let front = if stairs || info.class != Class::Piece || info.stand || event.is_some() || whole.is_some() || released {
                front
            } else if run_w >= 2 * run_d && matches!(front, Side::East | Side::West) {
                [Side::South, Side::North].into_iter().find(|&d| room_on(d)).unwrap_or(front)
            } else if run_d >= 2 * run_w && matches!(front, Side::North | Side::South) {
                [Side::East, Side::West].into_iter().find(|&d| room_on(d)).unwrap_or(front)
            } else {
                front
            };
            // rooms-read-c: a walked sofa standing free beside a table faces it (the Fan Clubs' side armchairs).
            let front = if n == "walked sofa" && !released && !(edge(Side::North) || edge(Side::West) || edge(Side::East)) {
                [Side::East, Side::West, Side::South, Side::North].into_iter().find(|d| feet.iter().any(|c| matches!(name(c.offset(d.step())), Some("table" | "desk")))).unwrap_or(front)
            } else {
                front
            };
            // The stairs' way between floors and the side one steps on from. Set dressing has none.
            let way: Option<(bool, Side)> = if stairs {
                // A side stairs' landing is its directional warp (above); else the open cell of the stairs beside the steps (its warp says up
                // or down). S5: the stair's foot is its warp: with no open cell of its own kind, the warp cell beside it is the landing.
                let side = side_stairs.iter().find(|(g, _, _)| feet.iter().any(|c| g.contains(c))).map(|(_, at, dx)| (*at, *dx));
                let landing = side.map(|(at, _)| at).or_else(|| group.iter().copied().find(|&c| !blocked(c))).or_else(|| {
                    map.warps
                        .iter()
                        .filter(|_| map.source.starts_with("SSAnne_"))
                        .filter(|w| w.source_index != LANE && matches!(map.shipped_behavior(w.at), 0x6C..=0x6F))
                        .find(|w| feet.iter().any(|c| (c.0 - w.at.0).abs() + (c.1 - w.at.1).abs() == 1))
                        .map(|w| w.at)
                });
                // Stairs go the way FireRed's own stairs warps that lead onto them go (`stairs_warps_of`): up for 0x6A, 0x6C and 0x6D, down for 0x6B,
                // 0x6E and 0x6F. Never the piece's name or the floor numbers of the map ids. With no such warp it is set dressing (the census test
                // names which).
                let ups: Vec<bool> = stairs_warps_of(map, &feet).iter().map(|w| matches!(map.shipped_behavior(w.at), 0x6A | 0x6C | 0x6D)).collect();
                // A side stairs is stepped on from its warp's side: east of the steps for a LEFT warp, west for a RIGHT one (above).
                let by_warp = side.map(|(_, dx)| if dx < 0 { Side::East } else { Side::West });
                let entry = by_warp
                    .or_else(|| landing.and_then(|l| [Side::South, Side::East, Side::North, Side::West].into_iter().find(|d| feet.contains(&l.offset(d.step()))).map(opposite)))
                    .unwrap_or(front);
                match ups.first() {
                    None => None,
                    Some(&up) if ups.iter().all(|&u| u == up) => Some((up, entry)),
                    Some(_) => panic!("{}: the stairs at {:?}: FireRed's stairs warps leading onto it say both up and down", map.source, feet),
                }
            } else {
                None
            };
            let against_wall = edge(Side::North) || edge(Side::West) || edge(Side::East);
            // D-965: a stairs the table calls plain "stairs" goes the way its FireRed stair warps go (`way`), so the plan names it "stairs up" or
            // "stairs down": the one name the importer makes its piece under (room-plans.json, rooms.json) and the room looks it up by
            // (models.rs RoomArt::look and missing, presentation.rs spawn_room). BUG-7f8e15da: the game's plan kept "stairs" while the import wrote
            // "stairs down", so the S.S. Anne 2F corridor drew no stairs at (3..4, 2..3) and closed the well with floor. A stairs with no stair warp
            // stays "stairs" (set dressing), and a room the newest release shipped keeps its pieces' kinds as shipped (RC-24).
            let kind = match (n, way) {
                ("stairs", Some((up, _))) if !kept => if up { "stairs up" } else { "stairs down" },
                _ => n,
            };
            out.pieces.push(Piece { kind: kind.to_string(), class: info.class, cells: feet, rect, front, stand: info.stand, against_wall, group: whole.map(|g| (g, k == 0)), stairs: way });
        }
    }
    // The floor is open under a stairwell.
    // (an escalator's warp cell is open and one steps on it to be carried: it stays floor, the piece covers it)
    let hole: HashSet<Cell> = out.pieces.iter().filter(|p| p.stairs.is_some_and(|(up, _)| !up)).flat_map(|p| p.cells.iter().copied().filter(|&c| blocked(c) || !p.kind.starts_with("escalator")).collect::<Vec<Cell>>()).collect();
    out.water = cells.iter().copied().filter(|&c| !band(c) && map.water(c) && matches!(name(c), Some("pool" | "sea" | "pier"))).collect();
    out.floor = cells.iter().copied().filter(|&c| !band(c) && !hole.contains(&c) && !out.water.contains(&c)).collect();
    // (Taken before broken_wall and ship_doors below change the floor: neither map has an invisible wall.)
    out.unseen = out.floor.iter().copied().filter(|&c| name(c) == Some("invisible wall")).collect();
    // 0.17.2 (C5): a way through set in a doorway's frame (the gates of Routes 2 and 22: the frame is three cells wide, its two side cells
    // wall, the way through a notch one cell wide) is a door one cell wide, with its mat on the floor row inside it, one cell wide: as wide
    // as the notch the room draws, never under the wall, never off the door.
    for w in map.warps.iter().filter(|w| w.source_index != LANE) {
        let c = w.at;
        let (n, s) = (Cell(c.0, c.1 - 1), Cell(c.0, c.1 + 1));
        let frame = |q: Cell| name(q) == Some("doorway") || q == c;
        if !map.in_bounds(c) || is_broken_wall(map, c) || out.openings.contains(&c) || out.doors.iter().any(|d| d.row.contains(&c)) || !band(n) || band(s) || !frame(Cell(c.0 - 1, c.1)) && !frame(Cell(c.0 + 1, c.1)) {
            continue;
        }
        if out.floor.contains(&s) {
            out.door_cells.push(c);
            out.door_mats.push(vec![s]);
            out.doors.push(Door { row: vec![c], mat: vec![s], toward: Cell(0, 1), framed: true });
        }
    }
    // league-rooms-doors (stills-11): a warp set in a thick wall: a run of at least two wall cells one cell wide (wall on both sides of each),
    // the warp at its far end, with floor beyond its near end (the Elite Four rooms' way in: two cells at the map's edge, the player
    // arrives on the warp's cell and walks the passage into the room). The warp has wall behind it (or lies on the map's edge), so it is
    // a way into the map, not a corridor open at both ends. Its door stands in the passage's last cell, at the floor, its mat on the
    // floor beyond; the passage's cells are door cells (the player walks them). By structure, no room is named: the test
    // `a_passage_through_a_thick_wall_has_its_door` pins the exact rooms it fires in. It runs before the way-out loop below, which
    // would put the door on the warp's cell, two cells off the floor, behind the wall cell.
    for w in map.warps.iter().filter(|w| w.source_index != LANE) {
        let c = w.at;
        if !map.in_bounds(c) || out.openings.contains(&c) || out.door_cells.contains(&c) || out.doors.iter().any(|d| d.row.contains(&c) || d.mat.contains(&c)) {
            continue;
        }
        for d in [Cell(0, -1), Cell(0, 1), Cell(-1, 0), Cell(1, 0)] {
            let side = Cell(d.1.abs(), d.0.abs());
            let flanked = |q: Cell| band(q.offset(side)) && band(Cell(q.0 - side.0, q.1 - side.1));
            let behind = Cell(c.0 - d.0, c.1 - d.1);
            if map.in_bounds(behind) && !band(behind) {
                continue;
            }
            let mut passage = Vec::new();
            let mut at = c;
            while map.in_bounds(at) && band(at) && flanked(at) {
                passage.push(at);
                at = at.offset(d);
            }
            if passage.len() >= 2 && out.floor.contains(&at) {
                let mouth = *passage.last().unwrap();
                out.door_cells.extend(passage.iter().copied());
                out.door_mats.push(vec![at]);
                out.doors.push(Door { row: vec![mouth], mat: vec![at], toward: d, framed: true });
                out.passage_doors.push(mouth);
                break;
            }
        }
    }
    // A way out through a broken wall (`is_broken_wall`: the burgled house's back) is its hole, drawn round the warp's cell.
    for c in ways_out_as_shipped(map).into_iter().filter(|c| is_broken_wall(map, *c)) {
        broken_wall(&mut out, c);
    }
    out.marked = cells.iter().copied().filter(|&c| matches!(name(c), Some("spin arrow" | "stop pad" | "warp pad" | "floor mark"))).collect();
    // (the ship's warps nothing reaches: they get no mat below)
    let dead_warps = if map.source.starts_with("SSAnne_") { ship_doors(map, &mut out) } else { Vec::new() };
    out.dead_warps = dead_warps.clone();
    // D-563: a way out (`ways_out`: a warp that fires, D-1106) nothing above draws (a cabin door of the S.S. ANNE, a door of SILPH CO.'s
    // halls, a Hideout lift) gets the marker FireRed shows there: the cell itself is a mat when it is floor; when it stands in the wall band
    // it is a door of that row with its mat on the floor cell beside it. What shows a marker is the census's one rule (`shows_marker`); the
    // hole of a broken wall is shown by its hole (drawn above), with no door and no mat.
    let steps = stair_steps(map, &out);
    // (stills8-missing-doors: a lift's way out is a dynamic warp (FireRed's SetDynamicWarp, `Map::dynamic_warps`), not in `warps`: the
    // Silph Co., Celadon store, Rocket Hideout and Trainer Tower lifts. The same rule marks it.)
    for c in ways_out_as_shipped(map) {
        if dead_warps.contains(&c) || !map.in_bounds(c) || shows_marker(map, &out, &steps, c) {
            continue;
        }
        if !band(c) {
            out.door_mats.push(vec![c]);
            continue;
        }
        // The floor beside it, else the nearest floor in line with it, up to six cells in (a way on the map's edge, a corridor's door in a
        // deep wall band, its neighbours wall tops): one rule for every way, so none is left bare.
        let found = (1..=6).find_map(|k| {
            [Cell(0, 1), Cell(0, -1), Cell(1, 0), Cell(-1, 0)].into_iter().find(|d| {
                let n = Cell(c.0 + d.0 * k, c.1 + d.1 * k);
                map.in_bounds(n) && !band(n)
            }).map(|d| (d, k))
        });
        if let Some((toward, k)) = found {
            let mat = Cell(c.0 + toward.0 * k, c.1 + toward.1 * k);
            out.door_cells.push(c);
            out.door_mats.push(vec![mat]);
            out.doors.push(Door { row: vec![c], mat: vec![mat], toward, framed: false });
        }
    }
    // room-low-blocks (c): a roof's wall of any kind (the ring at the map's edge too) is a parapet.
    if roof {
        for b in out.walls.iter_mut() {
            b.height = b.height.min(WALL_LOW);
        }
    } else {
        // posters-mid-floor: the wall a thing hangs on (its own cells and the ones behind its face) stands full height, or the thing stood upright over a low wall,
        // in mid-floor. The camera cuts such a wall like any other when it is in the way.
        let held: HashSet<Cell> = out.pieces.iter().filter(|p| p.class == Class::Wall).flat_map(|p| {
            let step = p.front.step();
            let (axis, way) = if step.0 != 0 { (0, step.0 as f32) } else { (1, step.1 as f32) };
            let along = 1 - axis;
            let behind = (p.rect.lo[axis] - way * 0.5).round() as i32;
            let span = (p.rect.lo[along] + 0.5).round() as i32..=(p.rect.hi[along] - 0.5).round() as i32;
            p.cells.iter().copied().chain(span.map(move |a| if axis == 0 { Cell(behind, a) } else { Cell(a, behind) }))
        }).collect();
        for b in out.walls.iter_mut().filter(|b| b.height == WALL_LOW) {
            let [x, z] = b.rect.centre();
            if held.contains(&Cell(x.round() as i32, z.round() as i32)) {
                b.height = WALL_HIGH;
            }
        }
    }
    if !rooms().rooms.iter().any(|r| r.map == map.source && r.released) {
        out.pieces = out.pieces.into_iter().flat_map(one_to_a_pot).collect();
    }
    out
}

/// Pots side by side are a plant each (FireRed draws a pot to a column), never one plant over them all.
pub(crate) fn one_to_a_pot(p: Piece) -> Vec<Piece> {
    let mut columns: Vec<i32> = p.cells.iter().map(|c| c.0).collect();
    columns.sort_unstable();
    columns.dedup();
    if p.kind != "plant" || columns.len() < 2 {
        return vec![p];
    }
    // (the piece stands as far inside each column's edges as the whole stood inside its own)
    let inset = p.rect.lo[0] - (columns[0] as f32 - 0.5);
    columns.into_iter().map(|x| Piece {
        cells: p.cells.iter().copied().filter(|c| c.0 == x).collect(),
        rect: Rect { lo: [x as f32 - 0.5 + inset, p.rect.lo[1]], hi: [x as f32 + 0.5 - inset, p.rect.hi[1]] },
        group: None,
        ..p.clone()
    }).collect()
}

/// A thing hung on the edge between the wall cell `wall` and the floor cell `room` beside it, facing the room.
pub(crate) fn edge_piece(kind: &str, wall: Cell, room: Cell) -> Piece {
    let d = Cell(room.0 - wall.0, room.1 - wall.1);
    let (front, rect) = match (d.0, d.1) {
        (0, 1) => (Side::South, Rect { lo: [wall.0 as f32 - 0.5, wall.1 as f32 + 0.5], hi: [wall.0 as f32 + 0.5, wall.1 as f32 + 0.5] }),
        (0, -1) => (Side::North, Rect { lo: [wall.0 as f32 - 0.5, wall.1 as f32 - 0.5], hi: [wall.0 as f32 + 0.5, wall.1 as f32 - 0.5] }),
        (1, 0) => (Side::East, Rect { lo: [wall.0 as f32 + 0.5, wall.1 as f32 - 0.5], hi: [wall.0 as f32 + 0.5, wall.1 as f32 + 0.5] }),
        _ => (Side::West, Rect { lo: [wall.0 as f32 - 0.5, wall.1 as f32 - 0.5], hi: [wall.0 as f32 - 0.5, wall.1 as f32 + 0.5] }),
    };
    Piece { kind: kind.to_string(), class: Class::Wall, cells: vec![wall], rect, front, stand: false, against_wall: true, group: None, stairs: None }
}

/// S3 (SSANNE-whole-fix): a way through of the ship is drawn on the face it is walked through, read from the warp's behaviour. A door
/// (0x69, a blocked cell stepped into from the open cell beside it) is a full-height door on the edge between the two, facing the open
/// cell; an arrow (0x62-0x65, an open cell pushed toward a side) is a door on the wall edge of that side, or, where that wall is the low
/// near wall, an opening with the mat on the warp cell. Stairs are S5's, dead warps (nothing reaches them) draw nothing.
/// Returns the cells of the warps nothing reaches (a dead warp: its cell is wall and no open cell lies beside it); they get no mat.
/// A dead warp's passage door and mat (made by `plan`'s thick-wall rule) are taken away here.
pub(crate) fn ship_doors(map: &Map, out: &mut Plan) -> Vec<Cell> {
    let near = [Cell(0, 1), Cell(0, -1), Cell(1, 0), Cell(-1, 0)];
    let reach = reachable_floor(map, out);
    // S7: an open cell nothing reaches (the kitchen's row 13, the 1F corridor's corners) is not room: wall mass, full height, not a pen.
    let lost: Vec<Cell> = out.floor.iter().copied().filter(|c| map.shipped_walkable(*c) && !reach.contains(c)).collect();
    for c in &lost {
        out.floor.retain(|f| f != c);
        out.walls.push(WallBox { rect: Rect::of_cell(*c), height: WALL_HIGH });
    }
    let mut made: Vec<Piece> = Vec::new();
    let mut open: Vec<(Cell, Cell, Cell)> = Vec::new();
    let mut hung_away: Vec<Cell> = Vec::new();
    for w in map.warps.iter().filter(|w| w.source_index != LANE) {
        let behavior = map.shipped_behavior(w.at);
        let (wall, room) = match behavior {
            0x69 => {
                let Some(f) = near.iter().map(|d| w.at.offset(*d)).find(|f| reach.contains(f)) else { continue };
                (w.at, f)
            }
            0x62..=0x65 => {
                let d = match behavior {
                    0x62 => Cell(1, 0),
                    0x63 => Cell(-1, 0),
                    0x64 => Cell(0, -1),
                    _ => Cell(0, 1),
                };
                if !reach.contains(&w.at) {
                    continue;
                }
                (w.at.offset(d), w.at)
            }
            _ => continue,
        };
        if out.pieces.iter().any(|p| p.stairs.is_some() && p.cells.iter().any(|c| (c.0 - w.at.0).abs() + (c.1 - w.at.1).abs() <= 1)) {
            continue;
        }
        // Already an opening of the plan (the cabins' exit: a 3-cell opening with its mat): drawn, as every house exit is.
        if out.openings.contains(&wall) {
            continue;
        }
        let full = out.walls.iter().find(|b| b.rect == Rect::of_cell(wall)).is_some_and(|b| b.height > WALL_LOW + 0.01);
        let door = behavior == 0x69;
        // A way to ANOTHER ROOM (the destination map is indoor in FireRed's data) is a door, never an opening with the daylight of the outdoors
        // (D-562's exit light is for a way out to the open): the made door stands on the edge, as on a full wall.
        let to_room = w.to_indoor == Some(true);
        if door || full || to_room {
            // The wall cell stands full height where the door is (never a ledge), and the hung door that was laid by the wall's own picture goes.
            for b in out.walls.iter_mut().filter(|b| b.rect == Rect::of_cell(wall)) {
                b.height = WALL_HIGH;
            }
            hung_away.extend([wall, room]);
            made.push(edge_piece("cabin door", wall, room));
        } else {
            open.push((wall, room, Cell(room.0 - wall.0, room.1 - wall.1)));
            hung_away.extend([wall, room]);
        }
    }
    out.pieces.retain(|p| !(p.kind == "cabin door" && p.cells.iter().any(|c| hung_away.iter().any(|h| (h.0 - c.0).abs() + (h.1 - c.1).abs() <= 1))));
    out.pieces.extend(made);
    for (wall, room, toward) in open {
        out.walls.retain(|b| b.rect != Rect::of_cell(wall));
        out.openings.push(wall);
        out.door_mats.push(vec![room]);
        out.doors.push(Door { row: vec![wall], mat: vec![room], toward: Cell(-toward.0, -toward.1), framed: false });
    }
    // A dead warp (its cell is wall, no open cell lies beside it) draws nothing: `plan`'s passage rule (a warp set in a thick wall) made its door,
    // its passage cells and its mat before this ran, so they go, the dead warp's own passage only (FireRed's 1F corridor has a live exterior door
    // at (19, 1) and a dead twin at (20, 0); the owner saw a mat with no warp).
    let dead: Vec<Cell> = map
        .warps
        .iter()
        .filter(|w| w.source_index != LANE && !reach.contains(&w.at) && !near.iter().any(|d| reach.contains(&w.at.offset(*d))))
        .map(|w| w.at)
        .collect();
    for &c in &dead {
        let along = |d: &Door| {
            let mouth = d.row[0];
            (mouth.0 - c.0) * d.toward.0 + (mouth.1 - c.1) * d.toward.1
        };
        let Some(i) = out.doors.iter().position(|d| {
            let (dx, dz) = (d.row[0].0 - c.0, d.row[0].1 - c.1);
            let k = along(d);
            d.row.len() == 1 && out.passage_doors.contains(&d.row[0]) && k >= 0 && (dx, dz) == (d.toward.0 * k, d.toward.1 * k)
        }) else {
            continue;
        };
        let d = out.doors.remove(i);
        let k = along(&d);
        let passage: Vec<Cell> = (0..=k).map(|j| Cell(c.0 + d.toward.0 * j, c.1 + d.toward.1 * j)).collect();
        out.door_cells.retain(|x| !passage.contains(x));
        out.door_mats.retain(|m| *m != d.mat);
        out.passage_doors.retain(|q| *q != d.row[0]);
    }
    dead
}

/// The cells of the room reached by walking from a live warp over cells the map shipped open (S7): read as shipped like the rest of the plan, so a
/// door a script shuts or a barrier it lowers never cuts the floor behind it off and turns it to wall (the League's rooms, BUG-4fc2a1f3).
pub fn reachable_floor(map: &Map, plan: &Plan) -> HashSet<Cell> {
    let mut seen: HashSet<Cell> = HashSet::new();
    // The seeds: a warp's own cell where it is open (an arrow), else the open cell beside it (a door's blocked cell).
    let open = |c: Cell| plan.floor.contains(&c) && map.shipped_walkable(c);
    let mut todo: Vec<Cell> = map
        .warps
        .iter()
        .filter(|w| w.source_index != LANE)
        .flat_map(|w| if open(w.at) { vec![w.at] } else { [Cell(0, 1), Cell(0, -1), Cell(1, 0), Cell(-1, 0)].iter().map(|d| w.at.offset(*d)).filter(|c| open(*c)).collect() })
        .collect();
    while let Some(c) = todo.pop() {
        if !seen.insert(c) {
            continue;
        }
        for d in [Cell(0, 1), Cell(0, -1), Cell(1, 0), Cell(-1, 0)] {
            let o = c.offset(d);
            if plan.floor.contains(&o) && map.shipped_walkable(o) && !seen.contains(&o) {
                todo.push(o);
            }
        }
    }
    seen
}

/// The floor FireRed's map name (or this game's map id) gives (B2F < B1F < 1F < 2F < ... < the roof), or none when the name has no floor in it.
pub fn floor_of(source: &str) -> Option<i32> {
    source.split('_').find_map(|part| {
        let p = part.to_ascii_uppercase();
        if p == "ROOF" || p == "ROOFTOP" {
            return Some(100);
        }
        let (basement, digits) = match p.strip_prefix('B') {
            Some(rest) => (true, rest),
            None => (false, p.as_str()),
        };
        let n: i32 = digits.strip_suffix('F')?.parse().ok()?;
        Some(if basement { -n } else { n })
    })
}

/// A set of cells as rectangles: from the first cell (row by row), as far right as the cells go, then as far down as
/// the whole run goes; again with what is left.
pub fn rectangles(cells: &[Cell]) -> Vec<Vec<Cell>> {
    let mut left: Vec<Cell> = cells.to_vec();
    left.sort_by_key(|c| (c.1, c.0));
    let mut out = Vec::new();
    while let Some(&first) = left.first() {
        let mut x1 = first.0;
        while left.contains(&Cell(x1 + 1, first.1)) {
            x1 += 1;
        }
        let mut z1 = first.1;
        while (first.0..=x1).all(|x| left.contains(&Cell(x, z1 + 1))) {
            z1 += 1;
        }
        let rect: Vec<Cell> = (first.1..=z1).flat_map(|z| (first.0..=x1).map(move |x| Cell(x, z))).collect();
        left.retain(|c| !rect.contains(c));
        out.push(rect);
    }
    out
}

/// The side of a piece that looks toward a point (the room's entrance).
pub(crate) fn toward(cells: &[Cell], at: [f32; 2]) -> Side {
    let n = cells.len().max(1) as f32;
    let (cx, cz) = (cells.iter().map(|c| c.0 as f32).sum::<f32>() / n, cells.iter().map(|c| c.1 as f32).sum::<f32>() / n);
    let (dx, dz) = (at[0] - cx, at[1] - cz);
    if dx.abs() > dz.abs() {
        if dx > 0. { Side::East } else { Side::West }
    } else if dz >= 0. {
        Side::South
    } else {
        Side::North
    }
}

pub(crate) fn opposite(s: Side) -> Side {
    match s {
        Side::South => Side::North,
        Side::North => Side::South,
        Side::East => Side::West,
        Side::West => Side::East,
    }
}

/// A thing hung on the wall: on the face of the wall the room lies in front of. `wall`: the cells of the wall mass.
pub(crate) fn hung_piece(kind: &str, cells: Vec<Cell>, inside: &dyn Fn(Cell) -> bool, foot: &dyn Fn(Cell) -> bool, wall: &dyn Fn(Cell) -> bool) -> Piece {
    let (x0, x1) = (cells.iter().map(|c| c.0).min().unwrap(), cells.iter().map(|c| c.0).max().unwrap());
    let (z0, z1) = (cells.iter().map(|c| c.1).min().unwrap(), cells.iter().map(|c| c.1).max().unwrap());
    let open = |d: Cell| cells.iter().any(|&c| !cells.contains(&c.offset(d)) && inside(c.offset(d)));
    let (front, rect) = if open(Cell(0, 1)) {
        // RC-11g: a thing on a foot-row cell hangs on the wall's plane above the foot.
        let bottom = cells.iter().filter(|c| c.1 == z1).any(|&c| foot(c));
        let z = if bottom { z1 as f32 - 0.5 } else { z1 as f32 + 0.5 };
        (Side::South, Rect { lo: [x0 as f32 - 0.5, z], hi: [x1 as f32 + 0.5, z] })
    } else if open(Cell(1, 0)) {
        (Side::East, Rect { lo: [x1 as f32 + 0.5, z0 as f32 - 0.5], hi: [x1 as f32 + 0.5, z1 as f32 + 0.5] })
    } else if open(Cell(-1, 0)) {
        (Side::West, Rect { lo: [x0 as f32 - 0.5, z0 as f32 - 0.5], hi: [x0 as f32 - 0.5, z1 as f32 + 0.5] })
    } else {
        // posters-mid-floor: on the upper row of a wall two cells deep, the thing is seen (as FireRed draws it) from the room below the wall's lower row: it goes down to that face.
        let mut z = z1 + 1;
        while wall(Cell(x0, z)) && !inside(Cell(x0, z)) && z - z1 < 3 {
            z += 1;
        }
        if z > z1 + 1 && inside(Cell(x0, z)) {
            (Side::South, Rect { lo: [x0 as f32 - 0.5, z as f32 - 0.5], hi: [x1 as f32 + 0.5, z as f32 - 0.5] })
        } else {
            (Side::North, Rect { lo: [x0 as f32 - 0.5, z0 as f32 - 0.5], hi: [x1 as f32 + 0.5, z0 as f32 - 0.5] })
        }
    };
    Piece { kind: kind.to_string(), class: Class::Wall, cells, rect, front, stand: false, against_wall: true, group: None, stairs: None }
}

/// RC-15: the warp cells that are a stairwell's own first step (a way through next to a stairs or escalator piece):
/// drawn as the stairs' step, never as a mat beside the stairwell.
pub fn stair_steps(map: &Map, plan: &Plan) -> Vec<(Cell, bool)> {
    let mut out: Vec<(Cell, bool)> = Vec::new();
    // A warp that decides a stairs piece (`stairs_warps_of`: it leads onto the piece's cells) is that piece's step.
    for p in &plan.pieces {
        let Some((way, _)) = p.stairs else { continue };
        for w in stairs_warps_of(map, &p.cells) {
            // A warp cell an escalator covers is the piece's own cell, not a step beside it.
            if !out.iter().any(|(c, _)| *c == w.at) && !plan.pieces.iter().any(|q| q.kind.starts_with("escalator") && q.cells.contains(&w.at)) {
                out.push((w.at, way));
            }
        }
    }
    for w in &map.warps {
        let beside = [Cell(0, 1), Cell(0, -1), Cell(1, 0), Cell(-1, 0)]
            .iter()
            .find_map(|d| plan.pieces.iter().find(|p| p.stairs.is_some() && p.cells.contains(&w.at.offset(*d))))
            .map(|p| (p.stairs.map_or(false, |(up, _)| up), ()));
        if let Some((up, _)) = beside {
            if !out.iter().any(|(c, _)| *c == w.at) && !plan.pieces.iter().any(|q| q.kind.starts_with("escalator") && q.cells.contains(&w.at)) {
                out.push((w.at, up));
            }
        }
    }
    out
}

/// A map the builder makes: listed in rooms.json, and its plan has every fixture named.
pub fn built(map: &Map) -> bool {
    // The answer is a fact of the map's data, and the camera asks it every frame (presentation::clear_boom_up_to): made once per map.
    static ANSWERS: OnceLock<std::sync::Mutex<HashMap<String, bool>>> = OnceLock::new();
    if !map.indoor || room(map).is_none() {
        return false;
    }
    let mut answers = ANSWERS.get_or_init(Default::default).lock().expect("the answers of rooms::built");
    *answers.entry(map.source.clone()).or_insert_with(|| plan(map).complete())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{cell_kinds::*, stair_lanes::*, open_sky::*, floor_geom::{step_runs, Rect, Side}};
    use crate::World;

    /// The owner's find of 2026-12-07 (0.17.3, "pressing just the first switch in LT. SURGE's gym removes all Let's Go assets"): a script's
    /// `setmetatile` (SURGE's beams going from shut to half to gone) changed the cells the room is matched on, a fixture then had a metatile
    /// with no row in the kind table, the plan was incomplete and the gym fell back to plain blocks. The room is matched on the map as it
    /// shipped: through the real scripts (the beams on, the first switch, the second switch) the room's plan stays complete and the same.
    #[test]
    fn a_script_s_setmetatile_never_changes_the_room_the_map_is_matched_on() {
        use crate::field::{Data as FieldData, Host, Step, Vm};
        let (field, core) = (FieldData::source(), crate::core::Data::source());
        let mut state = crate::core::State::new(&core, 1, 2);
        let mut w = world();
        let m = w.maps.iter_mut().find(|m| m.source == "VermilionCity_Gym").unwrap();
        let before = format!("{:?}", plan(m).pieces);
        assert!(plan(m).complete() && room(m).is_some(), "the gym is a room the plan completes as shipped");
        let mut changed = 0;
        use crate::gym_beams::{Beams, Glow};
        for (label, glow) in [("VermilionCity_Gym_EventScript_SetBeamsOn", Glow::Full), ("VermilionCity_Gym_EventScript_SetOneBeamOff", Glow::Half), ("VermilionCity_Gym_EventScript_SetBeamsOff", Glow::Off)] {
            let mut vm = Vm::start(&field, label).unwrap();
            for _ in 0..4096 {
                match vm.run(&field, &core, &mut state, 64).unwrap_or_else(|e| panic!("{label}: {e}")) {
                    Step::End => break,
                    Step::Host(Host::SetMetatile { x, y, metatile, impassable }) => {
                        m.set_metatile(Cell(i32::from(x), i32::from(y)), metatile, impassable);
                        changed += 1;
                    }
                    _ => {}
                }
            }
            assert!(plan(m).complete(), "{label}: the room is still complete (missing {:?}, unclear {:?})", plan(m).missing, plan(m).unclear);
            assert_eq!(format!("{:?}", plan(m).pieces), before, "{label}: the room's pieces are the shipped ones");
            // The gate's look follows the CURRENT cells (the room's own made barrier piece is not drawn there, presentation.rs): the beams
            // drawn are those of the cells' metatiles now, a lit bar stands only on a cell the player cannot walk, and none stand once off.
            let beams = Beams::of(m).unwrap();
            assert_eq!(beams.state(), Some(glow), "{label}: every bar cell shows the state the script made");
            let blocked: Vec<Cell> = beams.bars.iter().map(|b| b.0).filter(|c| !m.walkable(*c)).collect();
            match glow {
                Glow::Full => assert_eq!(beams.marked(), blocked, "{label}: a bar on every blocked cell"),
                Glow::Half => assert!(!beams.marked().is_empty(), "{label}: the bars flicker"),
                Glow::Off => assert!(beams.marked().is_empty() && blocked.is_empty(), "{label}: no bar, the way through open"),
            }
        }
        assert!(changed >= 10, "the scripts changed the gates' cells ({changed})");
    }

    /// Every script of a room map's own that asks for a `setmetatile` (the gyms' gates and quiz doors, the Hideout's and Silph Co.'s doors,
    /// Seafoam, Victory Road, the Mansion's switches): run from its first command, in a fresh state and in one with the story's flags set
    /// (so the branches behind a flag run too), with the metatiles it asks for applied to the map; after each the room's plan stays complete
    /// (the match is on the map as shipped), and at least the gyms and a door or two were really checked.
    #[test]
    fn every_script_s_setmetatile_on_a_room_map_leaves_its_plan_complete() {
        use crate::field::{Data as FieldData, Host, Step, Vm};
        let (field, core) = (FieldData::source(), crate::core::Data::source());
        let world = world();
        let rooms_here: Vec<&Map> = world.maps.iter().filter(|m| m.indoor && room(m).is_some() && plan(m).complete()).collect();
        assert!(!rooms_here.is_empty());
        let (mut ran, mut changed_maps) = (0, std::collections::BTreeSet::new());
        let mut labels: Vec<&String> = field.labels.keys().collect();
        labels.sort();
        for label in labels {
            let Some(m) = rooms_here.iter().find(|m| label.starts_with(&format!("{}_", m.source))) else { continue };
            for flags in [false, true] {
                let mut state = crate::core::State::new(&core, 1, 2);
                if flags {
                    for f in 0x21..0x300u16 {
                        state.events.flag_set(f);
                    }
                }
                let mut map = (*m).clone();
                let mut vm = match Vm::start(&field, label) {
                    Ok(vm) => vm,
                    Err(_) => continue,
                };
                let mut changed = false;
                for _ in 0..4096 {
                    match vm.run(&field, &core, &mut state, 64) {
                        Ok(Step::End) | Err(_) => break,
                        Ok(Step::Host(Host::SetMetatile { x, y, metatile, impassable })) => {
                            map.set_metatile(Cell(i32::from(x), i32::from(y)), metatile, impassable);
                            changed = true;
                        }
                        Ok(_) => {}
                    }
                }
                ran += 1;
                if changed {
                    changed_maps.insert(map.source.clone());
                    let p = plan(&map);
                    assert!(p.complete(), "{label} (flags set: {flags}): the room is incomplete after the script (missing {:?}, unclear {:?})", p.missing, p.unclear);
                    // The whole plan, not only that it is complete: the floor, walls, doors and every piece are those of the map as shipped (BUG-4fc2a1f3).
                    assert_eq!(format!("{p:?}"), format!("{:?}", plan(m)), "{label} (flags set: {flags}): the room is drawn differently after the script");
                }
            }
        }
        assert!(ran > 100, "scripts of room maps were run ({ran})");
        assert!(changed_maps.contains("VermilionCity_Gym"), "the Vermilion Gym's scripts were checked: {changed_maps:?}");
        assert!(changed_maps.iter().any(|s| s.starts_with("PokemonLeague_")), "the League's scripts were checked: {changed_maps:?}");
        eprintln!("setmetatile on room maps checked: {changed_maps:?}");
    }

    /// The Pokemon Mansion's columns are two or three of FireRed's cells high and whole pillars, not a pillar with wall blocks round it; the posts across a
    /// way are a rail, not wall blocks; the grey barred shutter keeps its lower row (it was named a shelf).
    #[test]
    fn the_mansions_columns_posts_and_shutters_are_what_firered_draws() {
        let w = world();
        let of = |source: &str| w.maps.iter().find(|m| m.source == source).unwrap();
        let first = of("PokemonMansion_1F");
        let p = plan(first);
        let pillars: Vec<_> = p.pieces.iter().filter(|q| q.kind == "pillar").collect();
        assert_eq!(pillars.len(), 10, "{pillars:?}");
        assert_eq!(pillars.iter().map(|q| q.cells.len()).sum::<usize>(), 4 * 2 + 6 * 3, "every cell of every column");
        let walled: HashSet<Cell> = p.walls.iter().map(|b| Cell(b.rect.centre()[0].round() as i32, b.rect.centre()[1].round() as i32)).collect();
        assert!(pillars.iter().flat_map(|q| &q.cells).all(|c| !walled.contains(c)), "no wall block on a column");
        for (source, x) in [("PokemonMansion_2F", 10), ("PokemonMansion_B1F", 12)] {
            let rows = if x == 10 { 30..33 } else { 10..13 };
            let p = plan(of(source));
            let rails: Vec<_> = p.pieces.iter().filter(|q| q.kind == "rail").map(|q| q.cells.clone()).collect();
            assert_eq!(rails, vec![rows.map(|z| Cell(x, z)).collect::<Vec<_>>()], "{source}: the posts one can have opened are one rail");
        }
        // the white post at the Trainer Tower lobby's counter is a post, not a fourth column of the elevator's door
        let lobby = plan(of("TrainerTower_Lobby"));
        assert!(lobby.pieces.iter().any(|q| q.kind == "pillar" && q.cells == [Cell(15, 8), Cell(15, 9)]), "the post by the elevator");
        assert!(lobby.pieces.iter().filter(|q| q.kind == "elevator door").all(|q| q.cells.iter().all(|c| c.0 > 15)), "the door is the door alone");
        for source in ["PokemonMansion_1F", "PokemonMansion_2F", "PokemonMansion_3F", "PokemonMansion_B1F"] {
            let m = of(source);
            let shelves = plan(m).pieces.into_iter().filter(|q| q.kind == "shelf").flat_map(|q| q.cells);
            assert!(shelves.into_iter().all(|c| !matches!(metatile(m, c).1, 0x300..=0x302 | 0x354..=0x356)), "{source}: a shutter's foot is no shelf");
        }
    }

    fn world() -> World {
        World::load(&crate::game_data("world.json")).unwrap()
    }

    /// RC-9: the released rooms not built yet keep today's look; the count is printed and checked exactly. All 25
    /// released rooms are in the game's import since 0.10.0's map import brought the last five (Pewter Museum 2F, the
    /// Pokemon Centers' upper floors, the Route 22 gate). A room counts as built when its picture, from the player's
    /// view and from above, shows every planned fixture in place and nothing wrong by the rulings (a doubtful room is
    /// not built); the others are named by rooms.json's status with the reason.
    const RELEASED_NOT_BUILT: usize = 0;
    /// Test 1's count over every imported indoor map: furniture and fixture cells in rooms not built yet, exactly (a room built, or a
    /// map imported, changes it; `the_fixture_cells_not_built_are_each_built_by_a_rule_or_need_nothing` says what each of them is).
    /// 0.20.0 rooms-kanto-rest: the line's 7,586 less the fixture cells of the six rooms it builds (Power Plant 1,960, Saffron Gym 272, Fuchsia Gym 102,
    /// Celadon Restaurant 69, Route 5 and Route 6 gates 50 each: 2,503) = 5,083. Cinnabar's Gym stays here until rooms-cinnabar-gym-gate-rule.
    const FIXTURE_CELLS_NOT_BUILT: usize = 2_475;
    // + the nine Sevii harbours (rooms-sevii-harbours-rc): 1,773 fixture cells fewer: piece rule 18, structure 1,755 (the line's 5,083 less these = 3,310), less Cinnabar's Gym, now a room (rooms-cinnabar-gym-gate-rule): its 313 fixture cells (piece rule 36, structure 277) = 2,997.
    // BUG-a75f8d23: less Five Island's Rocket Warehouse, now a room (its orange tables' front row is the table's, no railing): its 479 fixture cells (piece rule 131, structure 348) = 2,518.
    // D-1122: less LORELEI's house on Four Island, now a room (her dolls rest on her furniture, Npc::is_doll): its 43 fixture cells (piece rule 22, structure 21) = 2,475.

    fn built_maps(w: &World) -> Vec<&Map> {
        w.maps.iter().filter(|m| built(m)).collect()
    }

    /// ROOMS-WHOLE rule 3 (D-1411): the rugs FireRed draws in the houses and the gatehouses are pieces of their rooms' plans, laid on the floor one walks on.
    #[test]
    fn the_houses_and_gatehouses_lay_their_rugs() {
        let w = world();
        let without: Vec<&str> = ["VermilionCity_House1", "VermilionCity_House2", "VermilionCity_House3", "Route5_SouthEntrance", "Route6_NorthEntrance",
            "Route7_EastEntrance", "Route8_WestEntrance", "VermilionCity_PokemonFanClub", "Route5_PokemonDayCare", "SaffronCity_Dojo", "CinnabarIsland_PokemonLab_Lounge"]
            .into_iter()
            .filter(|source| !plan(w.maps.iter().find(|m| m.source == *source).expect("a room")).pieces.iter().any(|q| q.kind == "rug" && q.class == Class::Cover))
            .collect();
        assert!(without.is_empty(), "no rug: {without:?}");
    }

    /// kitchen-stove-tops (BUG-76f6efa9): the galley's three islands are one table each with their dishes on it, the first and the third with a sink at their lower
    /// end; no cell of an island is a wall block and none a stove.
    #[test]
    fn the_galleys_islands_are_tables_and_sinks() {
        let w = world();
        let p = plan(w.maps.iter().find(|m| m.source == "SSAnne_Kitchen").expect("the galley"));
        let span = |kind: &str| {
            let mut out: Vec<_> = p.pieces.iter().filter(|q| q.kind == kind && q.cells.iter().all(|c| (3..=8).contains(&c.1))).map(|q| {
                let (xs, zs): (Vec<_>, Vec<_>) = q.cells.iter().map(|c| (c.0, c.1)).unzip();
                (*xs.iter().min().unwrap(), *zs.iter().min().unwrap(), *xs.iter().max().unwrap(), *zs.iter().max().unwrap())
            }).collect();
            out.sort_unstable();
            out
        };
        assert_eq!(span("table"), [(3, 4, 4, 6), (7, 4, 8, 8), (11, 4, 12, 6)]);
        assert_eq!(span("sink"), [(3, 7, 4, 8), (11, 7, 12, 8)]);
        for c in p.pieces.iter().flat_map(|q| q.cells.iter()) {
            assert!(!p.walls.iter().any(|b| b.rect == Rect::of_cell(*c) && (3..=8).contains(&c.1) && (3..=12).contains(&c.0)), "a wall block on {c:?}");
        }
    }

    /// rooms-one-by-one, the gyms: the emblems on the back walls of Celadon's and Cinnabar's, Pewter's four little windows and Cerulean's four lamps are
    /// on their walls.
    #[test]
    fn the_gyms_back_walls_carry_what_firered_hangs_there() {
        let w = world();
        for (source, kind, cells) in [
            ("CeladonCity_Gym", "gym crest", &[(6, 0)][..]),
            ("CinnabarIsland_Gym", "gym crest", &[(5, 0)]),
            ("PewterCity_Gym", "window", &[(4, 1), (5, 1), (7, 1), (8, 1)]),
            ("CeruleanCity_Gym", "round window", &[(5, 1), (7, 1), (9, 1), (11, 1)]),
        ] {
            let p = plan(w.maps.iter().find(|m| m.source == source).expect(source));
            for &(x, z) in cells {
                assert!(p.pieces.iter().any(|q| q.kind == kind && q.cells.contains(&Cell(x, z))), "{source}: no {kind} at ({x}, {z})");
            }
        }
    }

    /// rooms-one-by-one, Silph Co.: the two beds of 8F and 9F are beds, and the president's desk on 11F is a desk, not low blocks of wall.
    #[test]
    fn silph_has_its_beds_and_the_presidents_desk() {
        let w = world();
        let of = |source: &str| plan(w.maps.iter().find(|m| m.source == source).expect(source));
        let held = |p: &Plan, kind: &str, x: i32, z: i32| p.pieces.iter().any(|q| q.kind == kind && q.cells.contains(&Cell(x, z)));
        // (the half of a bed one can step on is its `walked bed`)
        for (source, x, z) in [("SilphCo_8F", 19, 9), ("SilphCo_8F", 20, 9), ("SilphCo_9F", 0, 17), ("SilphCo_9F", 2, 17)] {
            let p = of(source);
            assert!(held(&p, "bed", x, z) || held(&p, "walked bed", x, z), "{source}: no bed at ({x}, {z})");
        }
        let top = of("SilphCo_11F");
        for (x, z) in [(7, 11), (11, 12), (7, 13), (11, 13)] {
            assert!(held(&top, "counter", x, z), "the president's desk at ({x}, {z})");
        }
    }

    /// rooms-one-by-one, the Pokemon Mansion and the Celadon Department Store: the Mansion's yellow tables are tables, not shutters; the store has its benches at
    /// the sides and its stools before the counters.
    #[test]
    fn the_mansions_tables_are_tables_and_the_store_has_its_benches_and_stools() {
        let w = world();
        let of = |source: &str| plan(w.maps.iter().find(|m| m.source == source).expect(source));
        let held = |p: &Plan, kind: &str, x: i32, z: i32| p.pieces.iter().any(|q| q.kind == kind && q.cells.contains(&Cell(x, z)));
        assert!(held(&of("PokemonMansion_1F"), "table", 7, 5), "the table beside the statue");
        // (the grey barred shutter across a way is FireRed's own, 2f8 to 2fa over 300 to 302 or 354 to 356; a table's metatiles never make one)
        let barred = w.maps.iter().find(|m| m.source == "PokemonMansion_B1F").unwrap();
        assert!(of("PokemonMansion_B1F").pieces.iter().filter(|q| q.kind == "shutter").flat_map(|q| &q.cells).all(|c| matches!(metatile(barred, *c).1, 0x2f8..=0x2fa | 0x300..=0x302 | 0x354..=0x356)), "a table drawn as a shutter");
        for (source, x, z) in [("CeladonCity_DepartmentStore_1F", 0, 9), ("CeladonCity_DepartmentStore_1F", 12, 9), ("CeladonCity_DepartmentStore_4F", 12, 12)] {
            assert!(held(&of(source), "walked sofa", x, z), "{source}: no bench at ({x}, {z})");
        }
        assert!(held(&of("CeladonCity_DepartmentStore_3F"), "stool", 1, 9), "no stool before the counter");
    }

    /// BUG-ed97c4ce, BUG-57c4942e: FireRed's rows of orange units are not low tables, shutters or crates, and its fish tanks are not pot plants.
    #[test]
    fn the_orange_units_and_the_fish_tanks_are_what_firered_draws() {
        let w = world();
        for (source, kind, cells) in [
            ("FiveIsland_RocketWarehouse", "conveyor unit", &[(3, 4), (4, 3), (7, 1), (7, 2), (8, 2)][..]),
            ("SilphCo_9F", "conveyor unit", &[(21, 15), (22, 16), (21, 17)]),
            ("VermilionCity_PokemonFanClub", "fish tank", &[(11, 5), (11, 8), (0, 6)]),
            ("Route5_PokemonDayCare", "fish tank", &[(0, 5)]),
        ] {
            let p = plan(w.maps.iter().find(|m| m.source == source).expect(source));
            for &(x, z) in cells {
                assert!(p.pieces.iter().any(|q| q.kind == kind && q.cells.contains(&Cell(x, z))), "{source}: no {kind} at ({x}, {z})");
            }
        }
    }

    /// D-1397 (R15): what FireRed has on cells one walks on is drawn too: the standing things as pieces one stands behind, the floor's own pictures as marks.
    #[test]
    fn every_thing_on_a_walked_cell_is_drawn() {
        let w = world();
        let of = |source: &str| plan(w.maps.iter().find(|m| m.source == source).expect(source));
        for (source, kind, cells) in [
            ("PokemonLeague_ChampionsRoom", "orb lamp", &[(1, 5), (11, 5), (1, 12), (11, 12)][..]),
            ("SilphCo_1F", "glass screen", &[(1, 13), (5, 13), (1, 16), (5, 16)]),
            ("SilphCo_7F", "glass screen", &[(30, 17)]),
        ] {
            let p = of(source);
            for &(x, z) in cells {
                assert!(p.pieces.iter().any(|q| q.kind == kind && !q.stand && q.cells.contains(&Cell(x, z))), "{source}: no {kind} at ({x}, {z})");
            }
        }
        for (source, cells) in [("CeladonCity_Gym", &[(4, 5), (6, 6)][..]), ("CeruleanCity_Gym", &[(3, 4), (7, 6), (13, 17)]),
            /* (frdraw PokemonTower_5F: the purified zone, x 10 to 12) */ ("PokemonTower_5F", &[(10, 8), (11, 9), (12, 10)]), ("Route25_SeaCottage", &[(2, 6), (3, 7), (11, 5), (12, 6)]),
            ("CeruleanCity_House2", &[(7, 3), (8, 4), (9, 4), (5, 2), (7, 6)]), ("CeruleanCity_BikeShop", &[(2, 4), (9, 6)]),
            ("CeladonCity_DepartmentStore_1F", &[(6, 2)]), ("CeladonCity_DepartmentStore_5F", &[(6, 2)]),
            /* painted floor a made room's own floor covered: the rug, the carpet round the desk, the diamonds */ ("CinnabarIsland_Gym", &[(4, 3), (5, 4), (6, 5)]), ("CeladonCity_DepartmentStore_1F", &[(2, 7), (5, 9), (10, 10)]), ("SaffronCity_Gym", &[(13, 11), (16, 11)]), ("TrainerTower_Lobby", &[(9, 11), (4, 12), (14, 13)]), ("PowerPlant", &[(3, 37), (6, 38), (3, 10), (5, 9)])] {
            let p = of(source);
            for &(x, z) in cells {
                assert!(p.marked.contains(&Cell(x, z)), "{source}: no floor mark at ({x}, {z})");
            }
        }
    }

    /// The Cinnabar Lab's yellow slatted tables with stools round them are tables, not crates.
    #[test]
    fn the_labs_yellow_tables_are_tables() {
        let w = world();
        for (source, cell) in [("CinnabarIsland_PokemonLab_Lounge", Cell(7, 5)), ("CinnabarIsland_PokemonLab_ExperimentRoom", Cell(11, 6))] {
            let p = plan(w.maps.iter().find(|m| m.source == source).expect(source));
            assert!(p.pieces.iter().any(|q| q.kind == "table" && q.cells.contains(&cell)), "{source}: no table at {cell:?}");
        }
    }

    /// R15: nothing FireRed has is left out. Every cell of every built room that FireRed draws a thing on holds a piece of the plan (or lies under
    /// one, or is a way through or water).
    #[test]
    fn no_thing_of_firereds_ends_with_no_piece() {
        let w = world();
        let mut bare = std::collections::BTreeMap::<(String, String), Vec<Cell>>::new();
        for m in built_maps(&w) {
            let p = plan(m);
            for z in 0..m.height() as i32 {
                for x in 0..m.width() as i32 {
                    let c = Cell(x, z);
                    let CellKind::Kind(k) = cell_kind(m, c) else { continue };
                    if !kinds().kinds.get(&k).is_some_and(|i| matches!(i.class, Class::Piece | Class::Wall | Class::Cover | Class::Cushion)) {
                        continue;
                    }
                    let holds = |c: Cell| p.pieces.iter().any(|q| q.cells.contains(&c) || q.class != Class::Wall && q.rect.covers(c) > 0.) || p.openings.contains(&c) || p.water.contains(&c) || p.unseen.contains(&c);
                    // The upper row of a tall thing (a counter's top, a palm's leaves) is held by the piece that stands under it.
                    // (told by the kind, walked or not, or by FireRed's own picture where a row names the foot otherwise: the Museum's desk)
                    let same = |o: Cell| matches!(cell_kind(m, o), CellKind::Kind(ref n) if n.trim_start_matches(WALKED) == k.trim_start_matches(WALKED))
                        || kinds().by_metatile.get(&metatile(m, o)).is_some_and(|n| n == &k);
                    let below = Cell(c.0, c.1 + 1);
                    let held = std::iter::successors(Some(c), |c| Some(Cell(c.0, c.1 + 1))).take_while(|o| m.in_bounds(*o) && same(*o)).any(holds)
                        // (the door's leaf stands on its foot, a row of another name: the S.S. Anne's cabin doors)
                        || p.pieces.iter().any(|q| q.kind == k && q.cells.contains(&below));
                    if !held && !crate::gym_gates::draws(m, c) {
                        bare.entry((m.source.clone(), k)).or_default().push(c);
                    }
                }
            }
        }
        assert!(bare.is_empty(), "{} things with no piece: {bare:?}", bare.len());
    }

    /// harbor-rooms (3): where the near wall stands against the door cell, for the four rooms the first reading names. Printed with --nocapture.
    #[test]
    fn near_wall_at_the_door_census() {
        let w = world();
        for (src, at) in [("PokemonLeague_AgathasRoom", (6, 10)), ("PokemonLeague_BrunosRoom", (6, 10)), ("PokemonLeague_LoreleisRoom", (6, 10)), ("TrainerTower_Roof", (5, 6)), ("PokemonLeague_LancesRoom", (6, 10))] {
            let Some(m) = w.maps.iter().find(|m| m.source == src) else { continue };
            let p = plan(m);
            let mut near: Vec<String> = p.walls.iter().filter(|b| { let [x, z] = b.rect.centre(); (x - at.0 as f32).abs() <= 2.6 && (z - at.1 as f32).abs() <= 2.6 }).map(|b| format!("{:?}..{:?} h{:.2}", b.rect.lo, b.rect.hi, b.height)).collect();
            near.sort();
            println!("NEARWALL {src}: map {}x{}, doors {:?}, mats {:?}, openings {:?}, floor has {at:?} {}; walls: {near:?}", m.width(), m.height(), p.door_cells, p.door_mats, p.openings, p.floor.contains(&Cell(at.0, at.1)));
        }
    }

    /// The rooms built, as the release's notes name them: the rooms whose pictures show no fault by the rulings
    /// (rooms.json's status says why each of the others is not). A room built later changes this list and the notes with it.
    #[test]
    fn the_built_rooms_are_the_ones_whose_pictures_pass() {
        let w = world();
        let mut built: Vec<&str> = built_maps(&w).iter().map(|m| m.source.as_str()).collect();
        built.sort_unstable();
        // RC-24: the rooms the newest release (0.10.11) ships as built are built whatever a later rule says.
        // The flag is on exactly these twenty-eight and on no other room, so it cannot be put on one to dodge the bound; the set grows
        // with every release.
        let mut flagged: Vec<&str> = rooms().rooms.iter().filter(|r| r.released).map(|r| r.map.as_str()).collect();
        flagged.sort_unstable();
        assert_eq!(
            flagged,
            [
                "CeruleanCity_BikeShop",
                "CeruleanCity_Gym",
                "CeruleanCity_House1",
                "CeruleanCity_House2",
                "CeruleanCity_House3",
                "CeruleanCity_House4",
                "CeruleanCity_House5",
                "CeruleanCity_Mart",
                "CeruleanCity_PokemonCenter_1F",
                "PalletTown_PlayersHouse_1F",
                "PalletTown_PlayersHouse_2F",
                "PalletTown_ProfessorOaksLab",
                "PalletTown_RivalsHouse",
                "PewterCity_Gym",
                "PewterCity_House1",
                "PewterCity_House2",
                "PewterCity_Mart",
                "PewterCity_Museum_1F",
                "PewterCity_PokemonCenter_1F",
                "Route22_NorthEntrance",
                "Route25_SeaCottage",
                "Route2_House",
                "Route4_PokemonCenter_1F",
                "ViridianCity_Gym",
                "ViridianCity_House",
                "ViridianCity_Mart",
                "ViridianCity_PokemonCenter_1F",
                "ViridianCity_School",
            ]
        );
        for m in &flagged {
            assert!(rooms().rooms.iter().any(|r| r.map == *m && r.status.is_empty()), "{m} was released as built");
        }
        assert_eq!(
            built,
            [
                "BirthIsland_Harbor",
                "CeladonCity_Condominiums_1F",
                "CeladonCity_Condominiums_2F",
                "CeladonCity_Condominiums_3F",
                "CeladonCity_Condominiums_Roof",
                "CeladonCity_Condominiums_RoofRoom",
                "CeladonCity_DepartmentStore_1F",
                "CeladonCity_DepartmentStore_2F",
                "CeladonCity_DepartmentStore_3F",
                "CeladonCity_DepartmentStore_4F",
                "CeladonCity_DepartmentStore_5F",
                "CeladonCity_DepartmentStore_Elevator",
                "CeladonCity_DepartmentStore_Roof",
                "CeladonCity_GameCorner",
                "CeladonCity_GameCorner_PrizeRoom",
                "CeladonCity_Gym",
                "CeladonCity_Hotel",
                "CeladonCity_House1",
                "CeladonCity_PokemonCenter_1F",
                "CeladonCity_PokemonCenter_2F",
                "CeladonCity_Restaurant",
                "CeruleanCity_BikeShop",
                "CeruleanCity_Gym",
                "CeruleanCity_House1",
                "CeruleanCity_House2",
                "CeruleanCity_House3",
                "CeruleanCity_House4",
                "CeruleanCity_House5",
                "CeruleanCity_Mart",
                "CeruleanCity_PokemonCenter_1F",
                "CeruleanCity_PokemonCenter_2F",
                "CinnabarIsland_Gym",
                "CinnabarIsland_Mart",
                "CinnabarIsland_PokemonCenter_1F",
                "CinnabarIsland_PokemonCenter_2F",
                "CinnabarIsland_PokemonLab_Entrance",
                "CinnabarIsland_PokemonLab_ExperimentRoom",
                "CinnabarIsland_PokemonLab_Lounge",
                "CinnabarIsland_PokemonLab_ResearchRoom",
                "FiveIsland_Harbor",
                "FiveIsland_House1",
                "FiveIsland_House2",
                "FiveIsland_PokemonCenter_1F",
                "FiveIsland_PokemonCenter_2F",
                "FiveIsland_ResortGorgeous_House",
                "FiveIsland_RocketWarehouse",
                "FourIsland_Harbor",
                "FourIsland_House1",
                "FourIsland_House2",
                "FourIsland_LoreleisHouse",
                "FourIsland_Mart",
                "FourIsland_PokemonCenter_1F",
                "FourIsland_PokemonCenter_2F",
                "FourIsland_PokemonDayCare",
                "FuchsiaCity_Gym",
                "FuchsiaCity_House1",
                "FuchsiaCity_House2",
                "FuchsiaCity_House3",
                "FuchsiaCity_Mart",
                "FuchsiaCity_PokemonCenter_1F",
                "FuchsiaCity_PokemonCenter_2F",
                "FuchsiaCity_SafariZone_Entrance",
                "FuchsiaCity_SafariZone_Office",
                "FuchsiaCity_WardensHouse",
                "IndigoPlateau_PokemonCenter_1F",
                "IndigoPlateau_PokemonCenter_2F",
                "LavenderTown_House1",
                "LavenderTown_House2",
                "LavenderTown_Mart",
                "LavenderTown_PokemonCenter_1F",
                "LavenderTown_PokemonCenter_2F",
                "LavenderTown_VolunteerPokemonHouse",
                "NavelRock_Harbor",
                "OneIsland_Harbor",
                "OneIsland_House1",
                "OneIsland_House2",
                "OneIsland_PokemonCenter_1F",
                "OneIsland_PokemonCenter_2F",
                "PalletTown_PlayersHouse_1F",
                "PalletTown_PlayersHouse_2F",
                "PalletTown_ProfessorOaksLab",
                "PalletTown_RivalsHouse",
                "PewterCity_Gym",
                "PewterCity_House1",
                "PewterCity_House2",
                "PewterCity_Mart",
                "PewterCity_Museum_1F",
                "PewterCity_Museum_2F",
                "PewterCity_PokemonCenter_1F",
                "PewterCity_PokemonCenter_2F",
                "PokemonLeague_AgathasRoom",
                "PokemonLeague_BrunosRoom",
                "PokemonLeague_ChampionsRoom",
                "PokemonLeague_HallOfFame",
                "PokemonLeague_LancesRoom",
                "PokemonLeague_LoreleisRoom",
                "PokemonMansion_1F",
                "PokemonMansion_2F",
                "PokemonMansion_3F",
                "PokemonMansion_B1F",
                "PokemonTower_1F",
                "PokemonTower_2F",
                "PokemonTower_3F",
                "PokemonTower_4F",
                "PokemonTower_5F",
                "PokemonTower_6F",
                "PokemonTower_7F",
                "PowerPlant",
                "RocketHideout_B1F",
                "RocketHideout_B2F",
                "RocketHideout_B3F",
                "RocketHideout_B4F",
                "RocketHideout_Elevator",
                "Route10_PokemonCenter_1F",
                "Route10_PokemonCenter_2F",
                "Route11_EastEntrance_1F",
                "Route11_EastEntrance_2F",
                "Route12_FishingHouse",
                "Route12_NorthEntrance_1F",
                "Route12_NorthEntrance_2F",
                "Route15_WestEntrance_1F",
                "Route15_WestEntrance_2F",
                "Route16_House",
                "Route16_NorthEntrance_1F",
                "Route16_NorthEntrance_2F",
                "Route18_EastEntrance_1F",
                "Route18_EastEntrance_2F",
                "Route22_NorthEntrance",
                "Route25_SeaCottage",
                "Route2_EastBuilding",
                "Route2_House",
                "Route2_ViridianForest_NorthEntrance",
                "Route2_ViridianForest_SouthEntrance",
                "Route4_PokemonCenter_1F",
                "Route4_PokemonCenter_2F",
                "Route5_PokemonDayCare",
                "Route5_SouthEntrance",
                "Route6_NorthEntrance",
                "Route7_EastEntrance",
                "Route8_WestEntrance",
                "SSAnne_1F_Corridor",
                "SSAnne_1F_Room1",
                "SSAnne_1F_Room2",
                "SSAnne_1F_Room3",
                "SSAnne_1F_Room4",
                "SSAnne_1F_Room5",
                "SSAnne_1F_Room6",
                "SSAnne_1F_Room7",
                "SSAnne_2F_Corridor",
                "SSAnne_2F_Room1",
                "SSAnne_2F_Room2",
                "SSAnne_2F_Room3",
                "SSAnne_2F_Room4",
                "SSAnne_2F_Room5",
                "SSAnne_2F_Room6",
                "SSAnne_3F_Corridor",
                "SSAnne_B1F_Corridor",
                "SSAnne_B1F_Room1",
                "SSAnne_B1F_Room2",
                "SSAnne_B1F_Room3",
                "SSAnne_B1F_Room4",
                "SSAnne_B1F_Room5",
                "SSAnne_CaptainsOffice",
                "SSAnne_Kitchen",
                "SafariZone_Center_RestHouse",
                "SafariZone_East_RestHouse",
                "SafariZone_North_RestHouse",
                "SafariZone_SecretHouse",
                "SafariZone_West_RestHouse",
                "SaffronCity_CopycatsHouse_1F",
                "SaffronCity_CopycatsHouse_2F",
                "SaffronCity_Dojo",
                "SaffronCity_Gym",
                "SaffronCity_House",
                "SaffronCity_Mart",
                "SaffronCity_MrPsychicsHouse",
                "SaffronCity_PokemonCenter_1F",
                "SaffronCity_PokemonCenter_2F",
                "SaffronCity_PokemonTrainerFanClub",
                "SevenIsland_Harbor",
                "SevenIsland_House_Room1",
                "SevenIsland_House_Room2",
                "SevenIsland_Mart",
                "SevenIsland_PokemonCenter_1F",
                "SevenIsland_PokemonCenter_2F",
                "SevenIsland_SevaultCanyon_House",
                "SilphCo_10F",
                "SilphCo_11F",
                "SilphCo_1F",
                "SilphCo_2F",
                "SilphCo_3F",
                "SilphCo_4F",
                "SilphCo_5F",
                "SilphCo_6F",
                "SilphCo_7F",
                "SilphCo_8F",
                "SilphCo_9F",
                "SilphCo_Elevator",
                "SixIsland_Harbor",
                "SixIsland_House",
                "SixIsland_Mart",
                "SixIsland_PokemonCenter_1F",
                "SixIsland_PokemonCenter_2F",
                "SixIsland_WaterPath_House1",
                "SixIsland_WaterPath_House2",
                "ThreeIsland_Harbor",
                "ThreeIsland_House1",
                "ThreeIsland_House2",
                "ThreeIsland_House3",
                "ThreeIsland_House4",
                "ThreeIsland_House5",
                "ThreeIsland_Mart",
                "ThreeIsland_PokemonCenter_1F",
                "ThreeIsland_PokemonCenter_2F",
                "TrainerTower_1F",
                "TrainerTower_2F",
                "TrainerTower_3F",
                "TrainerTower_4F",
                "TrainerTower_5F",
                "TrainerTower_6F",
                "TrainerTower_7F",
                "TrainerTower_8F",
                "TrainerTower_Elevator",
                "TrainerTower_Lobby",
                "TrainerTower_Roof",
                "TwoIsland_CapeBrink_House",
                "TwoIsland_Harbor",
                "TwoIsland_House",
                "TwoIsland_JoyfulGameCorner",
                "TwoIsland_PokemonCenter_1F",
                "TwoIsland_PokemonCenter_2F",
                "UndergroundPath_EastEntrance",
                "UndergroundPath_EastWestTunnel",
                "UndergroundPath_NorthEntrance",
                "UndergroundPath_NorthSouthTunnel",
                "UndergroundPath_SouthEntrance",
                "UndergroundPath_WestEntrance",
                "VermilionCity_Gym",
                "VermilionCity_House1",
                "VermilionCity_House2",
                "VermilionCity_House3",
                "VermilionCity_Mart",
                "VermilionCity_PokemonCenter_1F",
                "VermilionCity_PokemonCenter_2F",
                "VermilionCity_PokemonFanClub",
                "ViridianCity_Gym",
                "ViridianCity_House",
                "ViridianCity_Mart",
                "ViridianCity_PokemonCenter_1F",
                "ViridianCity_PokemonCenter_2F",
                "ViridianCity_School",
            ]
        );
        for r in rooms().rooms.iter().filter(|r| !r.status.is_empty()) {
            assert!(!built_maps(&w).iter().any(|m| m.source == r.map), "{} has a status and is built", r.map);
        }
    }

    #[test]
    fn every_listed_room_is_imported_and_built() {
        let w = world();
        // Every incomplete room is named at once (not only the first), with the metatiles that have no row.
        let mut bad = Vec::new();
        for r in rooms().rooms.iter().filter(|r| r.status.is_empty()) {
            let m = w.maps.iter().find(|m| m.source == r.map).unwrap_or_else(|| panic!("{} is not in the import", r.map));
            let p = plan(m);
            if !p.complete() {
                let mut ids: Vec<u16> = p.missing.iter().map(|(_, id)| *id).collect();
                ids.sort_unstable();
                ids.dedup();
                bad.push(format!("{}: metatiles with no row {:?}, unclear {:?}", r.map, ids, p.unclear));
            }
        }
        assert!(bad.is_empty(), "{} rooms are not complete:
{}", bad.len(), bad.join("
"));
        assert!(built_maps(&w).len() >= 2);
    }

    /// The S.S. ANNE's maps are rooms like the rest and are counted: every one is listed and its plan names every fixture
    /// (the deck is one whole Let's Go scene, its row says so, and the dock outside is not a room).
    #[test]
    fn the_s_s_anne_s_rooms_are_counted_and_built() {
        let w = world();
        let mut unbuilt = Vec::new();
        let mut n = 0;
        for m in w.maps.iter().filter(|m| m.source.starts_with("SSAnne_") && m.indoor && m.source != "SSAnne_Exterior" && m.source != "SSAnne_Deck") {
            n += 1;
            let missing: Vec<String> = (0..m.height() as i32)
                .flat_map(|z| (0..m.width() as i32).map(move |x| Cell(x, z)))
                .filter_map(|c| match cell_kind(m, c) { CellKind::Missing(t) => Some(format!("{:?}:{t:#x}", c)), _ => None })
                .collect();
            if !built(m) {
                unbuilt.push(format!("{} (listed {}, status {:?}, missing {:?})", m.source, room(m).is_some(), rooms().rooms.iter().find(|r| r.map == m.source).map(|r| r.status.clone()), missing));
            }
        }
        println!("rooms: {} S.S. ANNE rooms, {} not built: {unbuilt:#?}", n, unbuilt.len());
        assert_eq!(n, 24, "the ship's 24 rooms");
        assert!(unbuilt.is_empty(), "{unbuilt:#?}");
    }

    /// A pot with its leaves in the wall row over it is one plant on the pot's cell; a row of them is one each.
    #[test]
    fn a_plant_with_its_leaves_in_the_wall_stands_on_its_own_cell() {
        let w = world();
        for (source, x, pot) in [("CeladonCity_Condominiums_1F", 2, 7), ("SilphCo_11F", 7, 8)] {
            let p = plan(w.maps.iter().find(|m| m.source == source).unwrap());
            let q = p.pieces.iter().find(|q| q.kind == "plant" && q.cells.contains(&Cell(x, pot))).unwrap_or_else(|| panic!("{source}: no plant at ({x}, {pot})"));
            assert!(!q.cells.contains(&Cell(x, pot - 1)), "{source}: {:?}", q.cells);
        }
        // (a released room keeps the planters it shipped with, RC-24)
        for m in w.maps.iter().filter(|m| room(m).is_none_or(|r| !r.released)) {
            for q in plan(m).pieces.iter().filter(|q| q.kind == "plant") {
                assert!(q.cells.iter().all(|c| c.0 == q.cells[0].0), "{}: one plant over two pots {:?}", m.source, q.cells);
            }
        }
    }

    /// lavender-cabinets (BUG-88264516): FireRed's two blue cabinets are two cells each; neither is a block of wall.
    #[test]
    fn the_volunteer_houses_cabinets_are_two_cells_each() {
        let w = world();
        let p = plan(w.maps.iter().find(|m| m.source == "LavenderTown_VolunteerPokemonHouse").unwrap());
        for x in [0, 11] {
            assert!(p.pieces.iter().any(|q| q.kind == "fish tank" && q.cells.contains(&Cell(x, 4)) && q.cells.contains(&Cell(x, 5))), "the cabinet at column {x}: {:?}", p.pieces.iter().filter(|q| q.kind == "fish tank").map(|q| q.cells.clone()).collect::<Vec<_>>());
        }
    }

    /// underpass-black-blocks: the Underground Path's back wall keeps no low block between its lamps and stairs.
    #[test]
    fn the_underground_paths_back_wall_has_no_low_blocks_between_its_lamps() {
        let w = world();
        let tunnels: Vec<&Map> = w.maps.iter().filter(|m| m.source.starts_with("UndergroundPath_") && m.source.ends_with("Tunnel")).collect();
        assert!(!tunnels.is_empty());
        for m in tunnels {
            let low: Vec<i32> = plan(m).walls.iter().filter(|b| b.height == LEDGE && (b.rect.centre()[1] - 1.).abs() < 0.01).map(|b| b.rect.centre()[0] as i32).collect();
            assert!(low.is_empty(), "{}: low blocks on row 1 at columns {low:?}", m.source);
        }
    }

    #[test]
    fn a_wall_across_a_room_stands_behind_the_tall_pieces_on_it() {
        let w = world();
        let map = w.maps.iter().find(|m| m.source == "CeladonCity_Condominiums_3F").unwrap();
        let plan = plan(map);
        let shelves: Vec<&Piece> = plan.pieces.iter().filter(|p| p.kind == "bookshelf").collect();
        assert!(!shelves.is_empty() && shelves.iter().all(|p| p.cells.iter().all(|c| c.1 == 6)), "{shelves:?}");
        assert!((0..4).all(|x| !plan.floor.contains(&Cell(x, 5))), "the wall stands on the bookshelves' upper row");
    }

    #[test]
    fn a_row_of_windows_with_its_ends_is_one_window() {
        let w = world();
        let map = w.maps.iter().find(|m| m.source == "CeladonCity_Condominiums_RoofRoom").unwrap();
        let windows: Vec<usize> = plan(map).pieces.iter().filter(|p| p.kind.starts_with("window")).map(|p| p.cells.len()).collect();
        assert_eq!(windows, vec![4]);
    }

    /// Test 2: no piece covers more than half of a cell FireRed leaves open, except where one stands on it (FA-8);
    /// no wall does either. Test 6: the plan's walkable cells are FireRed's, exactly.
    #[test]
    fn nothing_stands_on_an_open_cell_and_the_walkable_cells_are_firereds() {
        let w = world();
        for m in built_maps(&w) {
            let p = plan(m);
            for z in 0..m.height() as i32 {
                for x in 0..m.width() as i32 {
                    let c = Cell(x, z);
                    // (12-22, changed: furniture FireRed draws on a walked cell stands on it, walking stays FireRed's; the floor check below holds that.)
                    let on: f32 = p.pieces.iter().filter(|q| !q.stand && q.class == Class::Piece && !q.kind.starts_with(WALKED)).map(|q| q.cells.iter().map(|f| Rect::of_cell(*f).covers(c)).sum::<f32>()).sum::<f32>()
                        + p.walls.iter().map(|b| b.rect.covers(c)).sum::<f32>();
                    let free = (p.floor.contains(&c) || p.water.contains(&c)) && on <= 0.5;
                    // S7: a ship's open cell that no way through reaches is wall mass, not room.
                    if m.terrain_walkable(c) && m.source.starts_with("SSAnne_") && !reachable_floor(m, &p).contains(&c) {
                        assert!(!p.floor.contains(&c), "{} {:?}: unreachable but floor", m.source, c);
                        continue;
                    }
                    // 0.19.0: an open cell no one can step on, under the wall, is that wall (`sealed`, every Center's (1,0)).
                    // (a cell with a behaviour of its own and nothing open beside it, the Cerulean Gym's lamp at (5, 1), is the same wall)
                    let shut = [Cell(0, 1), Cell(0, -1), Cell(1, 0), Cell(-1, 0)].iter().all(|d| !m.terrain_walkable(c.offset(*d)));
                    if (sealed(m, c) || shut) && p.walls.iter().any(|b| b.rect.covers(c) > 0.5) {
                        assert!(!p.floor.contains(&c), "{} {:?}: sealed wall but floor", m.source, c);
                        continue;
                    }
                    if m.terrain_walkable(c) {
                        assert!(on <= 0.5, "{} {:?}: open, covered {on}", m.source, c);
                        assert!(free, "{} {:?}: open but not floor", m.source, c);
                    } else {
                        // A blocked cell of the sea (a harbour's water, FireRed blocks the walk there) is water, which has no floor: only
                        // a floor cell it draws open is the fault. An invisible wall (Plan::unseen, Koga's maze) is FireRed's blocked cell drawn as floor, on purpose.
                        // A quiz gate (kind gate) is floor under its panel, which gym_gates draws from the cell.
                        let floor_free = p.floor.contains(&c) && on <= 0.5 && !crate::gym_gates::draws(m, c);
                        assert!(!floor_free || p.pieces.iter().any(|q| q.cells.contains(&c)) || p.unseen.contains(&c), "{} {:?}: blocked but drawn as open floor", m.source, c);
                    }
                }
            }
        }
    }

    /// Test 3: every blocked cell of a built room is at least half covered by a piece, a wall or a part of the
    /// room (the way-out openings, a stairwell), but FireRed's own invisible walls (Plan::unseen: Koga's maze, blocked and drawn as floor).
    #[test]
    fn every_blocked_cell_is_at_least_half_covered() {
        let w = world();
        for m in built_maps(&w) {
            let p = plan(m);
            for z in 0..m.height() as i32 {
                for x in 0..m.width() as i32 {
                    let c = Cell(x, z);
                    // A quiz gate (kind gate) is drawn by gym_gates from the cell, not by a piece of the plan.
                    if m.terrain_walkable(c) || crate::gym_gates::draws(m, c) {
                        continue;
                    }
                    let covered: f32 = p.pieces.iter().filter(|q| q.class != Class::Wall).map(|q| q.rect.covers(c)).sum::<f32>()
                        + p.walls.iter().map(|b| b.rect.covers(c)).sum::<f32>()
                        + if p.openings.contains(&c) || p.water.contains(&c) || p.unseen.contains(&c) { 1. } else { 0. };
                    assert!(covered >= 0.5 - 1e-4, "{} {:?} ({:?}) covered {covered}", m.source, c, cell_kind(m, c));
                }
            }
        }
    }

    /// league-rooms-doors: a warp set in a thick wall (a run of at least two wall cells one wide, wall on both sides, the warp at the far end,
    /// wall behind it or the map's edge, floor beyond the near end) has its door in the passage's last cell and its mat on the floor beyond,
    /// and every passage cell is a door cell (no second door on the warp's own cell). The rule names no room; this prints the rooms it fires in (for the PR body) and holds that the
    /// Elite Four rooms Lorelei, Bruno and Agatha (their way in: two cells at the map's edge) and the S.S. Anne's 1F corridor (its two ways out, (20,0) and (3,20)) are the rooms it fires in, exactly (pinned), each warp with
    /// exactly one door in its passage (none on the warp's own cell, none of the ship's cabin doors).
    #[test]
    fn a_passage_through_a_thick_wall_has_its_door() {
        let w = world();
        let mut fired = std::collections::BTreeMap::new();
        // every room with a plan, built or not: the rule runs in `plan` whether or not the room is complete
        for m in w.maps.iter().filter(|m| m.indoor && room(m).is_some()) {
            let p = plan(m);
            for mouth in &p.passage_doors {
                let d = p.doors.iter().find(|d| d.row == vec![*mouth]).unwrap_or_else(|| panic!("{}: the passage door {:?} is not among the doors", m.source, mouth));
                for c in &d.mat {
                    assert!(p.floor.contains(c), "{}: the mat cell {:?} of the passage door {:?} is not on the floor", m.source, c, d.row);
                }
                // every cell of the passage, from the warp to the door, is a door cell
                let mut matched = 0;
                for wp in m.warps.iter().filter(|wp| wp.source_index != LANE && (wp.at.0 == mouth.0 || wp.at.1 == mouth.1)) {
                    let (dx, dy) = ((mouth.0 - wp.at.0).signum(), (mouth.1 - wp.at.1).signum());
                    if (dx, dy) != (d.toward.0, d.toward.1) || !p.door_cells.contains(&wp.at) {
                        continue;
                    }
                    assert!(!p.doors.iter().any(|o| o.row != d.row && o.row.contains(&wp.at)), "{}: a second door stands on the warp {:?}", m.source, wp.at);
                    matched += 1;
                    let mut c = wp.at;
                    let mut cells = Vec::new();
                    loop {
                        assert!(p.door_cells.contains(&c), "{}: the passage cell {:?} is not a door cell", m.source, c);
                        cells.push(c);
                        if c == *mouth {
                            break;
                        }
                        c = Cell(c.0 + dx, c.1 + dy);
                    }
                    // The warp ends with exactly ONE door: one door of the plan stands in the passage, and the ship's own rule (ship_doors, which
                    // draws a "cabin door" piece for a warp of behaviour 0x69 or an arrow) places none beside it: it passes over a warp of behaviour 0.
                    let n = p.doors.iter().filter(|o| o.row.iter().all(|r| cells.contains(r))).count();
                    assert_eq!(n, 1, "{}: the warp {:?} ends with {n} doors in its passage", m.source, wp.at);
                    assert!(!p.pieces.iter().any(|q| q.kind == "cabin door" && q.cells.iter().any(|qc| cells.contains(qc))), "{}: a cabin door of the ship's rule stands in the passage of the warp {:?}", m.source, wp.at);
                }
                assert_eq!(matched, 1, "{}: the passage door {:?} must belong to exactly one warp", m.source, mouth);
            }
            if !p.passage_doors.is_empty() {
                fired.insert(m.source.clone(), p.passage_doors.clone());
            }
        }
        eprintln!("rooms: a passage through a thick wall has a door in {} room(s): {fired:?}", fired.len());
        // The list the rule fires in, pinned: a room gaining or losing a passage door changes this on purpose, never by accident.
        let rooms: Vec<&str> = fired.keys().map(|k| k.as_str()).collect();
        // (The S.S. Anne's 1F corridor is not among them: its warps (20,0) and (3,20) are dead twins of (19,1) and (2,18), nothing walks through
        // them, so `ship_doors` takes the passage door the rule made for each.)
        assert_eq!(rooms, ["PokemonLeague_AgathasRoom", "PokemonLeague_BrunosRoom", "PokemonLeague_LoreleisRoom"], "the rooms a passage door is made in");
        // The three Elite Four rooms: FireRed's way in is the warp at (6, 12) (data/maps/PokemonLeague_{Lorelei,Brunos,Agathas}Room/map.json
        // warp_events[0]), behind a wall of rows 11 and 12 with floor from row 10: the door stands in (6, 11), its mat on (6, 10). The warp at (6, 2)
        // (warp_events[1]) has one wall cell (row 2) before the floor at row 3, so it is no passage.
        for room in ["PokemonLeague_AgathasRoom", "PokemonLeague_BrunosRoom", "PokemonLeague_LoreleisRoom"] {
            assert_eq!(fired[room], [Cell(6, 11)], "{room}: the way in's passage door");
            let m = w.maps.iter().find(|m| m.source == room).unwrap_or_else(|| panic!("{room} is not in the world"));
            let p = plan(m);
            let d = p.doors.iter().find(|d| d.row == vec![Cell(6, 11)]).unwrap_or_else(|| panic!("{room}: no door on (6, 11)"));
            assert_eq!(d.mat, [Cell(6, 10)], "{room}: the way in's mat");
        }
    }

    /// 0.17.2 (C5, the owner's find: the Route 2 gate's two mats, one small and under the wall, one big and off its door): in every built
    /// room every door's mat lies on the floor inside the walls, is as wide as its door, and the mats of two doors that face each other
    /// are as wide as each other; every other way through (a warp) stands on the floor, never in a wall.
    #[test]
    fn every_doors_mat_is_as_wide_as_its_door_and_lies_on_the_floor() {
        let w = world();
        let (mut doors, mut ways, mut known) = (0, 0, 0);
        let mut known_rooms = std::collections::BTreeSet::new();
        for m in built_maps(&w) {
            let p = plan(m);
            for d in &p.doors {
                doors += 1;
                assert_eq!(d.mat.len(), d.row.len(), "{}: the door {:?} has a mat {:?} of another width", m.source, d.row, d.mat);
                for c in &d.mat {
                    assert!(p.floor.contains(c), "{}: the mat cell {:?} of the door {:?} is not on the floor", m.source, c, d.row);
                    assert!(!p.walls.iter().any(|b| b.rect.covers(*c) > 0.), "{}: the mat cell {:?} lies under a wall", m.source, c);
                }
            }
            for (i, a) in p.doors.iter().enumerate() {
                for b in &p.doors[i + 1..] {
                    let (ax, bx): (Vec<i32>, Vec<i32>) = (a.row.iter().map(|c| c.0).collect(), b.row.iter().map(|c| c.0).collect());
                    let facing = !a.framed && !b.framed && a.toward == Cell(-b.toward.0, -b.toward.1) && a.toward.0 == 0 && ax.iter().any(|x| bx.contains(x));
                    assert!(!facing || a.row.len() == b.row.len(), "{}: the doors {:?} and {:?} face each other and are of two widths", m.source, a.row, b.row);
                }
            }
            let steps: Vec<Cell> = stair_steps(m, &p).iter().map(|(c, _)| *c).collect();
            for wp in m.warps.iter().filter(|x| x.source_index != LANE) {
                let c = wp.at;
                if p.openings.contains(&c) || p.door_cells.contains(&c) || steps.contains(&c) || p.pieces.iter().any(|q| q.stairs.is_some() && q.cells.iter().any(|f| (f.0 - c.0).abs() + (f.1 - c.1).abs() <= 1)) {
                    continue;
                }
                // Known and counted, never skipped silently: a cabin or ship door drawn as a doorway frame in the wall band has its warp on
                // the frame (the door cell is the way through; no mat is wanted there). The rooms are listed in the output.
                if !p.floor.contains(&c) {
                    known += 1;
                    known_rooms.insert(m.source.clone());
                    continue;
                }
                ways += 1;
                assert!(p.floor.contains(&c) && !p.walls.iter().any(|b| b.rect.covers(c) > 0.), "{}: the way through {:?} is not on the floor inside the walls", m.source, c);
            }
        }
        println!("rooms: {doors} doors checked, {ways} other ways through, {known} known (named): {known_rooms:?}");
        assert!(doors >= 30);
    }

    /// D-1024 (`look-arrival-cell-player-on-counter-bloc`): the cell another map's warp puts the player on is plain floor: it is never a
    /// stairs' `LANE` warp (`complete_stair_warps`) and never a stairs step (`stair_steps`), over every built room. A step that is a
    /// FireRed warp of its own (not `LANE`) is the real way through and stays. The faults are listed by room and cell.
    #[test]
    fn a_cell_another_maps_warp_arrives_at_is_never_a_stairs_lane_or_step() {
        let w = world();
        let arrivals = w.landing_floor();
        let mut faults: Vec<String> = Vec::new();
        for m in built_maps(&w) {
            let Some(cells) = arrivals.get(&m.id) else { continue };
            let steps = stair_steps(m, &plan(m));
            for c in cells {
                if m.warps.iter().any(|x| x.at == *c && x.source_index == LANE) {
                    faults.push(format!("{} {:?}: a lane warp", m.source, c));
                }
                if steps.iter().any(|(s, _)| s == c) && !m.warps.iter().any(|x| x.at == *c && x.source_index != LANE) {
                    faults.push(format!("{} {:?}: a stairs step that is no FireRed warp", m.source, c));
                }
            }
        }
        faults.sort();
        assert!(faults.is_empty(), "{} cells: {faults:#?}", faults.len());
    }

    /// D-1024: where the player stood on coming down the stairs of Silph Co. 3F, 5F and 9F and the S.S. Anne's 1F corridor was a riser (a lane warp
    /// drawn as a step). The real warp beside it still warps and is the stairs' step; the cell below it is plain walkable floor with no warp;
    /// the stairs of the other rooms keep their lane warps (`every_cell_of_the_stairs_warps_in_every_room`). BUG-d65a974e: he now lands on the
    /// real warp, FireRed's down-left stairs (`arrival_cell`), and the cell below stays floor (`World::landing_floor`).
    #[test]
    fn the_arrival_cell_beside_a_real_stairs_warp_is_plain_floor_and_the_real_warp_warps() {
        let w = world();
        let (arrivals, floor) = (w.arrival_cells(), w.landing_floor());
        for (source, warp, arrival) in [("SilphCo_3F", Cell(28, 2), Cell(28, 3)), ("SilphCo_5F", Cell(28, 2), Cell(28, 3)), ("SilphCo_9F", Cell(16, 2), Cell(16, 3)), ("SSAnne_1F_Corridor", Cell(28, 17), Cell(28, 18))] {
            let m = w.maps.iter().find(|m| m.source == source).unwrap();
            assert!(arrivals[&m.id].contains(&warp) && !arrivals[&m.id].contains(&arrival), "{source}: {warp:?} is where a warp lands");
            assert!(floor[&m.id].contains(&arrival), "{source}: {arrival:?} is the floor below the landing");
            assert!(m.warps.iter().any(|x| x.at == warp && x.source_index != LANE), "{source}: the real warp {warp:?} is still a FireRed warp");
            assert!(stair_steps(m, &plan(m)).iter().any(|(c, _)| *c == warp), "{source}: the real warp {warp:?} is still the stairs' step");
            assert!(!m.warps.iter().any(|x| x.at == arrival), "{source}: {arrival:?} warps nowhere");
            assert!(m.shipped_walkable(arrival), "{source}: {arrival:?} is walkable floor");
        }
    }

    /// BUG-9267638e (play test K06 on 549df225). The player came down from the captain's office (the HM01 beat) onto the
    /// S.S. Anne 2F corridor's stairs at (30, 2). He could not leave: (30, 3), the only open cell beside it, was a lane warp back up.
    /// In FireRed (30, 3) is plain floor (MB_NORMAL, no warp event, SSAnne_2F_Corridor map.json) and the way off the stairs.
    /// Here it is floor too. The step south lands on it, the walk from (30, 2) reaches the corridor and the ship's way out, and
    /// the stairs still go up from (30, 3).
    #[test]
    fn the_captains_stairs_on_the_ss_anne_2f_corridor_lead_off_onto_its_floor() {
        use crate::route::{At, reach_report, step};
        let w = world();
        let corridor = w.maps.iter().find(|m| m.source == "SSAnne_2F_Corridor").unwrap();
        let office = w.maps.iter().find(|m| m.source == "SSAnne_CaptainsOffice").unwrap();
        let stairs = office.warps.iter().find(|x| x.map == corridor.id && x.source_index != LANE).expect("the office's stairs down");
        assert_eq!((stairs.to, crate::arrival_cell(&w, &corridor.id, stairs.to).0), (Cell(30, 2), Cell(30, 2)), "the office's stairs land on (30, 2)");
        assert!(w.arrival_cells()[&corridor.id].contains(&Cell(30, 2)));
        assert!(!corridor.warps.iter().any(|x| x.at == Cell(30, 3)), "(30, 3) is FireRed's floor: no warp, no lane");
        assert_eq!(floor_beside(corridor, Cell(30, 2), &[]), vec![Cell(30, 3)], "(30, 3) is the stairs' one way off");
        let at = |c: Cell| At { map: corridor.id.clone(), cell: c, elevation: corridor.elevation(c) };
        assert_eq!(step(&w, &at(Cell(30, 2)), crate::SOUTH), Some(at(Cell(30, 3))), "the step south off the stairs lands on the corridor's floor");
        let reach = reach_report(&w, &at(Cell(30, 2)));
        let cells = |id: &str| reach.iter().find(|(m, _)| m == id).map_or(0, |r| r.1);
        assert!(cells(&corridor.id) > 30, "the corridor is reached: {reach:?}");
        assert!(cells("ssanne_1f_corridor") > 0, "the way down to 1F, and off the ship, is reached: {reach:?}");
        // The stairs still go up: from (30, 3) the step north onto (30, 2), FireRed's own up-right stairs, stands him on them, and east from
        // on them takes him to the office (TryArrowWarp, BUG-d65a974e).
        assert_eq!(step(&w, &at(Cell(30, 3)), crate::NORTH), Some(at(Cell(30, 2))));
        assert_eq!(step(&w, &at(Cell(30, 2)), crate::EAST).map(|a| a.map), Some(office.id.clone()));
    }

    /// The owner (2026-12-07): "way too many places have stairs that go upstairs and warp into places that have stairs that go upstairs".
    /// A stair's model goes up or down by where its warp leads: over every stair warp of every built room the way drawn is compared with the
    /// way of the stair it arrives at (one up and one down, never two alike) and with FireRed's floor in the two map names (up when the other
    /// floor is higher); the maps whose floor the name does not give are listed. The count of faults is printed and must be none.
    #[test]
    fn every_stair_warp_pair_goes_one_up_and_one_down() {
        let w = world();
        let maps = built_maps(&w);
        let steps: HashMap<&str, Vec<(Cell, bool)>> = maps.iter().map(|m| (m.id.as_str(), stair_steps(m, &plan(m)))).collect();
        let (mut pairs, mut faults, mut unread) = (0, Vec::new(), std::collections::BTreeSet::new());
        for m in &maps {
            for wp in m.warps.iter().filter(|x| x.source_index != LANE) {
                let Some(&(_, up)) = steps[m.id.as_str()].iter().find(|(c, _)| *c == wp.at) else { continue };
                let dest = w.maps.iter().find(|d| d.id == wp.map);
                // The way the stair it arrives at is drawn (the step nearest the arrival cell), when that room is built too.
                let there = steps.get(wp.map.as_str()).and_then(|v| {
                    let gap = |c: &Cell| (c.0 - wp.to.0).abs() + (c.1 - wp.to.1).abs();
                    v.iter().min_by_key(|(c, _)| gap(c)).filter(|(c, _)| gap(c) <= 1)
                });
                pairs += 1;
                if let Some(&(_, up2)) = there {
                    if up == up2 {
                        faults.push(format!("{} {:?} {} and {} {:?} {} are both {}", m.source, wp.at, m.id, wp.map, wp.to, dest.map_or("?", |d| d.source.as_str()), if up { "up" } else { "down" }));
                    }
                }
                match (floor_of(&m.source), dest.and_then(|d| floor_of(&d.source))) {
                    (Some(a), Some(b)) if a != b => {
                        if (b > a) != up {
                            faults.push(format!("{} {:?} leads {} floor {} -> {} but is drawn {}", m.source, wp.at, wp.map, a, b, if up { "up" } else { "down" }));
                        }
                    }
                    (Some(_), Some(_)) => {}
                    _ => {
                        unread.insert(m.source.clone());
                    }
                }
            }
        }
        faults.sort();
        faults.dedup();
        println!("stairs: {pairs} stair warps checked, {} faults, floor not readable from the name: {unread:?}", faults.len());
        for f in &faults {
            println!("stairs fault: {f}");
        }
        assert!(pairs >= 20, "{pairs} stair warps");
        assert!(faults.is_empty(), "{} stair warps are drawn the wrong way: {faults:#?}", faults.len());
    }

    /// S1 (the owner, 2026-12-07: "a bunch of warp points here with no door drawn for them", in the 1F and the B1F corridors and the cabins):
    /// S3: every live way through of every S.S. ANNE room is drawn on the face it is walked through: a door (0x69) or an arrow into a full
    /// wall has a made door on the edge between the warp's cells facing the open cell; an arrow into the low near wall an opening with its mat
    /// on the warp cell; a stair's step is S5's. The warps with none are printed and must be none.
    #[test]
    fn every_warp_of_the_ship_has_its_door_drawn() {
        let w = world();
        let (mut warps, mut doors, mut bare) = (0, 0, Vec::new());
        for m in built_maps(&w).into_iter().filter(|m| m.source.starts_with("SSAnne_")) {
            let p = plan(m);
            let steps: Vec<Cell> = stair_steps(m, &p).iter().map(|(c, _)| *c).collect();
            let reach = reachable_floor(m, &p);
            for wp in m.warps.iter().filter(|x| x.source_index != LANE) {
                let b = m.behavior(wp.at);
                let live = reach.contains(&wp.at) || [Cell(0, 1), Cell(0, -1), Cell(1, 0), Cell(-1, 0)].iter().any(|d| reach.contains(&wp.at.offset(*d)));
                if !live || steps.contains(&wp.at) {
                    continue;
                }
                warps += 1;
                // The door of this warp: a made door whose wall cell is the warp's (door) or the cell it is pushed into (arrow), facing the open cell.
                let facing_open = |q: &Piece| {
                    let open = q.cells[0].offset(q.front.step());
                    reach.contains(&open) && (open == wp.at || q.cells[0] == wp.at)
                };
                let door = p.pieces.iter().any(|q| q.kind == "cabin door" && q.cells.len() == 1 && facing_open(q));
                let opening = p.openings.iter().any(|o| p.door_mats.iter().any(|mat| mat.contains(&wp.at) && (o.0 - wp.at.0).abs() + (o.1 - wp.at.1).abs() == 1));
                if door || opening {
                    doors += 1;
                } else if !(p.door_cells.contains(&wp.at) || p.door_mats.iter().any(|mat| mat.contains(&wp.at)) || b == 0) {
                    bare.push(format!("{} {:?} ({b:#x}) -> {}", m.source, wp.at, wp.map));
                }
            }
        }
        println!("rooms: ship live warps {warps}, drawn on their face {doors}, bare {}: {bare:?}", bare.len());
        assert!(doors >= 20, "{doors} doors drawn");
        assert!(bare.is_empty(), "warps of the ship with no door drawn on their face: {bare:#?}");
    }

    /// Doors of the ship (owner 12-10, v0.19.4: every cabin door was a flat slab of the outdoors' light, and the 1F corridor's far end had a mat with no
    /// warp): (1) a live arrow warp whose destination map is indoor in FireRed's data (`Warp::to_indoor`, set by `World::load`) is a made cabin door on
    /// the wall edge it is pushed into, never an opening (an opening is drawn with the exit light of the outdoors; a room's own exit opening stays as it was);
    /// (2) a dead warp (nothing reaches it) has no door, passage cell or mat.
    #[test]
    fn a_way_to_another_room_is_a_door_and_a_dead_warp_draws_nothing() {
        let w = world();
        let (mut to_room, mut with_door, mut own_exits, mut openings_left, mut dead_seen) = (0, 0, 0, Vec::new(), Vec::new());
        for m in built_maps(&w).into_iter().filter(|m| m.source.starts_with("SSAnne_")) {
            let p = plan(m);
            let reach = reachable_floor(m, &p);
            let beside = |c: Cell| [Cell(0, 1), Cell(0, -1), Cell(1, 0), Cell(-1, 0)].iter().map(|d| c.offset(*d)).filter(|x| reach.contains(x)).collect::<Vec<Cell>>();
            for wp in m.warps.iter().filter(|x| x.source_index != LANE) {
                if !reach.contains(&wp.at) && beside(wp.at).is_empty() {
                    dead_seen.push(format!("{} {:?}", m.source, wp.at));
                    let c = wp.at;
                    assert!(p.dead_warps.contains(&c), "{}: the dead warp {c:?} is in the plan's dead warps", m.source);
                    assert!(
                        !p.door_cells.contains(&c) && !p.door_mats.iter().any(|x| x.contains(&c)) && !p.doors.iter().any(|x| x.row.contains(&c) || x.mat.contains(&c)),
                        "{}: a dead warp {c:?} has a door or a mat",
                        m.source
                    );
                }
                let d = match m.behavior(wp.at) {
                    0x62 => Cell(1, 0),
                    0x63 => Cell(-1, 0),
                    0x64 => Cell(0, -1),
                    0x65 => Cell(0, 1),
                    _ => continue,
                };
                if wp.to_indoor != Some(true) || !reach.contains(&wp.at) {
                    continue;
                }
                to_room += 1;
                let wall = wp.at.offset(d);
                // A room's own exit (its data names the cell an exit opening) is drawn as every house exit is: this PR leaves it.
                if cell_kind(m, wall) == CellKind::Kind("exit opening".into()) {
                    own_exits += 1;
                    continue;
                }
                if p.pieces.iter().any(|q| q.kind == "cabin door" && q.cells == vec![wall] && reach.contains(&q.cells[0].offset(q.front.step()))) {
                    with_door += 1;
                }
                if p.openings.contains(&wall) {
                    openings_left.push(format!("{} {:?}", m.source, wp.at));
                }
            }
        }
        println!("rooms: ship arrows to another room {to_room}, a room's own exit {own_exits}, each other with its made door {with_door}, still an opening {}, dead warps {}: {dead_seen:?}", openings_left.len(), dead_seen.len());
        assert!(to_room >= 20, "{to_room} arrows to another room");
        assert_eq!(with_door + own_exits, to_room, "every arrow to another room that is not a room's own exit has its made cabin door");
        assert!(openings_left.is_empty(), "an arrow to another room is drawn as an opening: {openings_left:?}");
        assert!(dead_seen.iter().any(|d| d.starts_with("SSAnne_1F_Corridor") && d.ends_with("Cell(20, 0)")), "the corridor's dead twin at (20, 0) is a dead warp: {dead_seen:?}");
    }

    /// S5: a stair's foot is its warp. The Captain's way up from the 2F corridor (30, 2) is entered from the west, the Captain's office's way down
    /// (3, 7) from the east: the warp cell is the cell in front of the entry side, whatever its kind.
    #[test]
    fn a_ship_stair_is_entered_from_the_side_its_warp_lies_on() {
        let w = world();
        for (source, at, side) in [("SSAnne_2F_Corridor", Cell(30, 2), Side::West), ("SSAnne_CaptainsOffice", Cell(3, 7), Side::East)] {
            let m = built_maps(&w).into_iter().find(|m| m.source == source).unwrap();
            let p = plan(m);
            let stair = p.pieces.iter().find(|q| q.stairs.is_some() && q.cells.iter().any(|c| (c.0 - at.0).abs() + (c.1 - at.1).abs() == 1)).unwrap_or_else(|| panic!("{source}: no stairs beside {at:?}"));
            assert_eq!(stair.stairs.map(|(_, entry)| entry), Some(side), "{source}");
        }
    }

    /// S5 (owner 12-07, the rival on the 2F corridor walked out of the wall): every stair warp cell of the ship is the foot of a drawn flight: the
    /// flight's first step is the warp cell, its cells lie on the side opposite the one the player steps on from, so a warp never shows as a mat beside
    /// its flight. The warps with none are named; the other rooms' stair warps are printed, not asserted.
    #[test]
    fn every_ship_stair_warp_is_the_foot_of_a_drawn_flight() {
        let w = world();
        let (mut feet, mut bad, mut others) = (0, Vec::new(), Vec::new());
        for m in built_maps(&w) {
            let p = plan(m);
            for x in m.warps.iter().filter(|x| x.source_index != LANE && matches!(m.behavior(x.at), 0x6C..=0x6F)) {
                let foot = p.pieces.iter().any(|q| {
                    q.stairs.is_some_and(|(_, entry)| q.cells.contains(&x.at.offset(opposite(entry).step())))
                });
                if m.source.starts_with("SSAnne_") {
                    feet += 1;
                    if !foot {
                        bad.push(format!("{} {:?}: a stair warp that is not the foot of a drawn flight", m.source, x.at));
                    }
                } else if !foot {
                    others.push(format!("{} {:?}", m.source, x.at));
                }
            }
        }
        println!("rooms: ship stair warps {feet}, other rooms' stair warps with no flight foot {others:?}");
        assert!(feet >= 2, "the ship's stair warps were found ({feet})");
        assert!(bad.is_empty(), "{bad:#?}");
    }

    /// day-care-bench-broken (BUG-dc1a0a5f): the two plants down the Day Cares' and the Fan Club's side walls are plants from their upper tiles on; no wall block
    /// stands on the first one's upper cell.
    #[test]
    fn the_first_of_two_stacked_plants_is_no_wall_block() {
        let w = world();
        for (source, x, z) in [("Route5_PokemonDayCare", 0, 4), ("FourIsland_PokemonDayCare", 0, 4), ("VermilionCity_PokemonFanClub", 0, 5)] {
            // (frdraw Route5_PokemonDayCare and VermilionCity_PokemonFanClub, the left wall: blue tanks with weed, BUG-57c4942e)
            let kind = "fish tank";
            let p = plan(w.maps.iter().find(|m| m.source == source).unwrap());
            let c = Cell(x, z);
            assert!(!p.walls.iter().any(|b| b.rect == Rect::of_cell(c)), "{source}: a wall block on the plant's upper cell ({x}, {z})");
            assert!(p.pieces.iter().any(|q| q.kind == kind && q.cells.contains(&c)), "{source}: ({x}, {z}) is no {kind}'s");
        }
    }

    /// elevator-door-not-drawn (BUG-34d12de0): the elevator's door of a room whose back wall stands flush is on that wall's face, in front of the red mat, not a cell
    /// behind it inside the wall (the Celadon Department Store's floors and Silph Co.'s).
    #[test]
    fn an_elevator_door_is_on_the_face_of_its_wall() {
        let w = world();
        for source in ["CeladonCity_DepartmentStore_1F", "CeladonCity_DepartmentStore_2F", "SilphCo_2F"] {
            let p = plan(w.maps.iter().find(|m| m.source == source).unwrap());
            let q = p.pieces.iter().find(|q| q.kind == "elevator door").unwrap_or_else(|| panic!("{source}: no elevator door"));
            let foot = q.cells.iter().map(|c| c.1).max().unwrap();
            // Silph Co. 2F's foot row is not one straight run: it keeps a drawn ledge, and the door stands on the wall's plane above it (RC-11g).
            let ledge = p.walls.iter().any(|b| b.height == LEDGE && b.rect == Rect::of_cell(Cell(q.cells[0].0, foot)));
            assert!(!ledge || source == "SilphCo_2F", "{source}: its wall stands flush");
            let face = foot as f32 + if ledge { -0.5 } else { 0.5 };
            assert!(q.front == Side::South && q.rect.lo[1] >= face - 0.01, "{source}: the door stands at {} with its wall's face at {face}", q.rect.lo[1]);
        }
    }

    /// R15 (was S4, "only on the hull"): a porthole FireRed draws on a partition between cabins is drawn there too, flat on that wall: every porthole
    /// cell of the ship's rooms holds one (frdraw SSAnne_1F_Room1: the round window beside the cabin's door).
    #[test]
    fn every_porthole_fire_red_draws_is_on_its_wall() {
        let w = world();
        let (mut drawn, mut bare) = (0, Vec::new());
        for m in built_maps(&w).into_iter().filter(|m| m.source.starts_with("SSAnne_")) {
            let p = plan(m);
            for c in (0..m.height() as i32).flat_map(|z| (0..m.width() as i32).map(move |x| Cell(x, z))) {
                if cell_kind(m, c) != CellKind::Kind("porthole".into()) {
                    continue;
                }
                drawn += 1;
                if !p.pieces.iter().any(|q| q.kind == "porthole" && q.class == Class::Wall && q.cells.contains(&c)) {
                    bare.push(format!("{} {c:?}", m.source));
                }
            }
        }
        assert!(drawn > 20, "the ship has its portholes: {drawn}");
        assert!(bare.is_empty(), "portholes FireRed draws that no wall holds: {bare:?}");
    }

    /// Test 7: the kind table names only metatiles that exist; every fixture metatile of a built room has a row
    /// (and every kind a class); each correction matches a fixture cell of a built room.
    #[test]
    fn the_kind_table_names_what_exists_and_the_corrections_match() {
        let k = kinds();
        assert!(k.by_metatile.len() > 600, "{} metatiles", k.by_metatile.len());
        for ((ts, id), kind) in &k.by_metatile {
            let (first, count) = *k.tilesets.get(ts).unwrap_or_else(|| panic!("{ts} has no count"));
            assert!(*id >= first && *id < first + count, "{ts} {id:03x} does not exist ({first:03x}+{count})");
            assert!(k.kinds.contains_key(kind), "{kind} has no class");
        }
        // RC-5: Oak's lab's chart.
        assert_eq!(k.by_metatile.get(&("secondary/lab".to_string(), 0x29f)).map(String::as_str), Some("picture"));
        let w = world();
        for m in built_maps(&w) {
            assert!(plan(m).missing.is_empty());
        }
        for row in &rooms().corrections {
            let m = w.maps.iter().find(|m| m.source == row.map).unwrap_or_else(|| panic!("correction for {}: no such map", row.map));
            let listed = rooms().rooms.iter().any(|r| r.map == row.map);
            assert!(listed && is_fixture(m, row.at), "correction {} {:?} ({}) matches nothing", row.map, row.at, row.why);
        }
    }

    /// 0.17.2: the Hideout's barrier is shut when the map loads: its own script sets four metatiles with collision (B1F at (20,19),
    /// B4F at (17,12)), so the plan must hold them from the first frame, whatever the story has done.
    #[test]
    fn the_hideouts_shut_barrier_is_part_of_its_plan_from_the_first_frame() {
        let w = world();
        for (source, (x, z)) in [("RocketHideout_B1F", (20, 19)), ("RocketHideout_B4F", (17, 12))] {
            let mut m = w.maps.iter().find(|m| m.source == source).unwrap().clone();
            for (dx, dz, id) in [(0, 0, 0x2ce), (1, 0, 0x2cf), (0, 1, 0x2d6), (1, 1, 0x2d7)] {
                m.set_metatile(Cell(x + dx, z + dz), id, true);
            }
            let p = plan(&m);
            assert!(p.complete(), "{source}: missing {:?}, unclear {:?}", p.missing, p.unclear);
        }
    }

    /// RC-11: a piece that is not a rectangle is drawn as its rectangles.
    #[test]
    fn a_piece_that_is_not_a_rectangle_is_its_rectangles() {
        // A counter round the nurse: a row of seven with two arms of three and two above it.
        let mut cells: Vec<Cell> = (4..=10).map(|x| Cell(x, 3)).collect();
        cells.extend([Cell(4, 2), Cell(5, 2), Cell(6, 2), Cell(9, 2), Cell(10, 2)]);
        let r = rectangles(&cells);
        assert_eq!(r.len(), 3);
        assert_eq!(r.iter().map(|x| x.len()).sum::<usize>(), cells.len());
        assert!(!r.iter().flatten().any(|c| *c == Cell(7, 2) || *c == Cell(8, 2)), "the nurse's cells stay open");
    }

    /// RC-21: a person is never inside furniture. In every built room, no person of FireRed's plan stands on a cell that
    /// the plan also gives to a fixture standing on the floor (a flat floor piece, a rug or a cushion, is walked on and
    /// does not count).
    #[test]
    fn nobody_stands_inside_a_fixture() {
        let w = world();
        let mut inside = Vec::new();
        for m in built_maps(&w) {
            let p = plan(m);
            // (a newspaper or clipboard is an object lying on its table, not a person standing in it; so is a doll, D-1122: LORELEI's rest
            // on her tables and her bookshelf at a doll's size)
            for n in m.npcs.iter().filter(|n| !n.invisible && n.graphics != "OBJ_EVENT_GFX_CLIPBOARD" && !n.is_doll()) {
                for q in p.pieces.iter().filter(|q| q.class == Class::Piece && !q.stand && q.stairs.is_none()) {
                    if q.rect.covers(n.at) > 0.02 {
                        inside.push(format!("{}: {} at {:?} stands in the {} at {:?}", m.source, n.name, n.at, q.kind, q.cells));
                    }
                }
            }
        }
        assert!(inside.is_empty(), "{inside:#?}");
    }

    /// The shipped plan and today's, without the backed chairs that shipped as stools (12-22, rooms-read-c, decided: the five shipped
    /// houses' blue chairs with backs are chairs now, turned to their table): where a shipped "seat" is a chair today, both are left out.
    fn but_the_chairs_given_backs(all: &serde_json::Value, now: Vec<serde_json::Value>, shipped: &serde_json::Value) -> (Vec<serde_json::Value>, Vec<serde_json::Value>) {
        let shipped: Vec<serde_json::Value> = shipped.as_array().unwrap().clone();
        let given: Vec<serde_json::Value> = shipped.iter()
            .filter(|p| p["kind"] == "seat" && all.as_array().unwrap().iter().any(|n| n["cells"] == p["cells"] && (n["kind"] == "chair" || n["kind"] == "walked chair")))
            .map(|p| p["cells"].clone())
            .collect();
        let keep = |v: Vec<serde_json::Value>| v.into_iter().filter(|p| !given.contains(&p["cells"])).collect();
        (keep(now), keep(shipped))
    }

    /// BUG-a75f8d23: Five Island's Rocket Warehouse is built. Its orange tables are two cells deep: the orange top (3f0 3f1, or 3f2 3f3 in the
    /// wall row of the back wall's tables) over the front, its orange panel with slats (3f8 3f9, FireRed's map.bin). The kind table called the
    /// front a railing, a structure no rule lays, so its 14 blocked cells had no place and the room waited with a status. The front is the
    /// table's: every one of the 14 cells is in a table piece, and the room's plan is complete.
    #[test]
    fn what_fire_red_places_on_a_chair_rests_on_the_chair() {
        let w = world();
        let m = w.maps.iter().find(|m| m.source == "VermilionCity_PokemonFanClub").expect("the fan club");
        let p = plan(m);
        let under = rest_under(&p, Cell(4, 6)).expect("SEEL's cell has its chair");
        // (12-22: the Fan Clubs' side armchairs are two cells long, so they are sofas by their kind.)
        assert!(under.stand && (under.kind.ends_with("chair") || under.kind.ends_with("sofa")), "{}", under.kind);
    }

    #[test]
    fn the_rocket_warehouse_is_built_with_its_tables_two_cells_deep() {
        let w = world();
        let m = w.maps.iter().find(|m| m.source == "FiveIsland_RocketWarehouse").expect("the warehouse");
        let fronts: Vec<Cell> = (0..m.height() as i32)
            .flat_map(|z| (0..m.width() as i32).map(move |x| Cell(x, z)))
            .filter(|&c| matches!(metatile(m, c), (ref ts, 0x3f8 | 0x3f9) if ts == "secondary/silph_co"))
            .collect();
        assert_eq!(fronts.len(), 14, "the tables' fronts as the map ships");
        let p = plan(m);
        assert!(p.complete(), "missing {:?}, unclear {:?}", p.missing, p.unclear);
        for c in &fronts {
            // (BUG-ed97c4ce: these rows are FireRed's orange conveyor units, made as themselves)
            assert_eq!(cell_kind(m, *c), CellKind::Kind("conveyor unit".into()), "{c:?}: the front is the unit's");
            assert!(p.pieces.iter().any(|q| q.kind == "conveyor unit" && q.cells.contains(c)), "{c:?}: in a unit");
            let top = Cell(c.0, c.1 - 1);
            assert!(matches!(metatile(m, top).1, 0x3f0..=0x3f3), "{top:?}: the orange top over the front");
        }
        assert!(built(m), "the warehouse is a built room");
        assert!(rooms().rooms.iter().any(|r| r.map == m.source && r.status.is_empty()), "rooms.json gives it no status");
    }

    /// D-1122 (BUG-a75f8d23, the other half): LORELEI's house on Four Island is built. Her dolls (FireRed's doll script, Npc::is_doll) rest on
    /// the furniture under them as a ball does, never stand in it as people do (RC-21 holds): SEEL, PIKACHU, MEOWTH and CHANSEY on the
    /// yellow table, PSYDUCK on the checked one, and PIDGEOT and FEAROW, in the wall row, on the bookshelf standing against that wall below
    /// them. The rest stand on her floor. Every doll is drawn as a thing (no person of the people table), a Pokemon's at a doll's size.
    #[test]
    fn lorelei_s_dolls_rest_on_her_furniture_and_her_house_is_built() {
        let w = world();
        // Every object of the import, its hiding flag or not (World::load keeps free play's, those with none; a Story game's actors hold the rest).
        let raw: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(crate::game_data("world.json")).unwrap()).unwrap();
        let all: Vec<(String, crate::Npc)> = raw["maps"]
            .as_array()
            .unwrap()
            .iter()
            .flat_map(|m| m["npcs"].as_array().into_iter().flatten().map(move |n| (m["source"].as_str().unwrap_or_default().to_string(), n)))
            .map(|(s, n)| (s, serde_json::from_value::<crate::Npc>(n.clone()).unwrap()))
            .collect();
        let dolls: Vec<(&str, &crate::Npc)> = all.iter().filter(|(_, n)| n.is_doll()).map(|(s, n)| (s.as_str(), n)).collect();
        let count = |source: &str| dolls.iter().filter(|(s, _)| *s == source).count();
        assert_eq!((count("FourIsland_LoreleisHouse"), count("SaffronCity_CopycatsHouse_2F"), dolls.len()), (14, 2, 16), "FireRed's dolls: LORELEI's 13 Pokemon and her LAPRAS doll, COPYCAT's 2");
        let people = crate::people_models::table();
        for (source, n) in &dolls {
            assert!(!people.is_person(&n.graphics), "{source}: the doll {} is drawn as a person", n.graphics);
            if let Some(row) = people.row(&n.graphics).filter(|r| r.kind == crate::people_models::Kind::Pokemon) {
                let s = crate::people_models::doll_scale(row.foot, 0.);
                let [half, behind, ahead] = row.foot.expect("a Pokemon's footprint");
                assert!(s < 1. && ((2. * half).max(behind + ahead) * s - crate::people_models::DOLL_SIZE).abs() < 1e-4, "{}: drawn {s}", n.graphics);
            }
        }
        let m = w.maps.iter().find(|m| m.source == "FourIsland_LoreleisHouse").expect("LORELEI's house");
        assert!(built(m), "LORELEI's house is a built room");
        assert!(rooms().rooms.iter().any(|r| r.map == m.source && r.status.is_empty()), "rooms.json gives it no status");
        let p = plan(m);
        assert!(p.complete(), "missing {:?}, unclear {:?}", p.missing, p.unclear);
        let mut on: Vec<(String, String, Cell)> = dolls
            .iter()
            .filter(|(s, _)| *s == m.source)
            .filter_map(|(_, n)| doll_rest(&p, n.at).map(|(q, c)| (n.graphics.trim_start_matches("OBJ_EVENT_GFX_").to_string(), q.kind.clone(), c)))
            .collect();
        on.sort_by(|x, y| x.0.cmp(&y.0));
        let want: Vec<(String, String, Cell)> = [
            ("CHANSEY", "table", Cell(10, 4)),
            ("FEAROW", "bookshelf", Cell(10, 1)),
            ("MEOWTH", "table", Cell(9, 4)),
            ("PIDGEOT", "bookshelf", Cell(9, 1)),
            ("PIKACHU", "table", Cell(9, 3)),
            ("PSYDUCK", "table", Cell(6, 4)),
            ("SEEL", "table", Cell(10, 3)),
        ]
        .into_iter()
        .map(|(g, k, c)| (g.to_string(), k.to_string(), c))
        .collect();
        assert_eq!(on, want);
    }

    /// RC-27: Misty's pool is water, not floor: the water cells of Cerulean's gym (one may surf on them, as FireRed's) are in the
    /// plan's water and have no floor, and every other cell one can walk on there is floor.
    #[test]
    fn cerulean_gyms_pool_is_water_and_its_walkways_are_floor() {
        let w = world();
        let m = w.maps.iter().find(|m| m.source == "CeruleanCity_Gym").unwrap();
        let p = plan(m);
        assert!(p.water.len() > 60, "the pool's cells: {}", p.water.len());
        for c in &p.water {
            assert!(m.water(*c) && !p.floor.contains(c), "{c:?}: water has no floor");
        }
        for z in 0..m.height() as i32 {
            for x in 0..m.width() as i32 {
                let c = Cell(x, z);
                if m.terrain_walkable(c) && !m.water(c) {
                    assert!(p.floor.contains(&c) && !p.water.contains(&c), "{c:?}: a walkway is floor");
                }
            }
        }
    }

    /// D-1389 (the harbours as docks): a quay's green railings are pieces on floor, never wall boxes; the sea at the pier's end (the rim cells and the
    /// gangway's 0x2ad) is water with no floor. Every one of the island harbours.
    #[test]
    fn a_harbours_rails_are_pieces_on_floor_and_no_wall_box() {
        let w = world();
        let m = w.maps.iter().find(|m| m.source == "OneIsland_Harbor").unwrap();
        let p = plan(m);
        for x in 7..=10 {
            let c = Cell(x, 7);
            assert!(m.water(c) && p.water.contains(&c) && !p.floor.contains(&c), "{c:?}: the water under the pier's end is water, no floor");
        }
        let rail = Cell(6, 4);
        assert!(!m.terrain_walkable(rail) && p.floor.contains(&rail) && !p.water.contains(&rail), "{rail:?}: the rail stands on floor");
        assert!(p.pieces.iter().any(|q| q.kind == "quay rail" && q.cells.contains(&rail)), "{rail:?}: in a run of rail");
        // the near railing along the bottom is a rail too
        assert!(p.pieces.iter().any(|q| q.kind == "quay rail" && q.cells.contains(&Cell(0, 12))), "the near rail");
    }

    /// The gyms and the Elite Four's rooms: the map, the leader's place in FireRed's own map.json (x, y, MOVEMENT_TYPE_FACE_DOWN for all of
    /// them) read from pret/pokefirered's data/maps/<map>/map.json object_events, and `at` the one object of the champion's two.
    const LEADER_ROOMS: [(&str, &str, i32, i32); 13] = [
        ("PewterCity_Gym", "Brock", 6, 5),
        ("CeruleanCity_Gym", "Misty", 8, 6),
        ("VermilionCity_Gym", "LtSurge", 5, 2),
        ("CeladonCity_Gym", "Erika", 6, 4),
        ("FuchsiaCity_Gym", "Koga", 7, 13),
        ("SaffronCity_Gym", "Sabrina", 14, 11),
        ("CinnabarIsland_Gym", "Blaine", 5, 4),
        ("ViridianCity_Gym", "Giovanni", 2, 2),
        ("PokemonLeague_LoreleisRoom", "Lorelei", 6, 5),
        ("PokemonLeague_BrunosRoom", "Bruno", 6, 5),
        ("PokemonLeague_AgathasRoom", "Agatha", 6, 5),
        ("PokemonLeague_LancesRoom", "Lance", 6, 8),
        ("PokemonLeague_ChampionsRoom", "", 6, 8),
    ];

    /// The cells a room's own script shuts and opens with `setmetatile` (pret/pokefirered data/maps/<map>/scripts.inc): SURGE's beams, the
    /// quiz doors of BLAINE's gym. FireRed's map.bin has them shut; the puzzle opens them, so the way in counts them as passable.
    fn gates(source: &str) -> Vec<Cell> {
        let cells: &[(i32, i32)] = match source {
            "VermilionCity_Gym" => &[(3, 6), (3, 7), (4, 6), (4, 7), (5, 6), (5, 7), (6, 6), (6, 7), (7, 6), (7, 7)],
            "CinnabarIsland_Gym" => &[
                (5, 8), (5, 9), (5, 10), (5, 16), (5, 17), (5, 18), (6, 8), (6, 9), (6, 10), (6, 16), (6, 17), (6, 18), (7, 10), (7, 18),
                (11, 21), (11, 22), (11, 23), (17, 8), (17, 9), (17, 10), (17, 15), (17, 16), (17, 17), (18, 8), (18, 9), (18, 10),
                (18, 15), (18, 16), (18, 17), (19, 10), (19, 17), (26, 8), (26, 9), (26, 10), (27, 8), (27, 9), (27, 10), (28, 10),
            ],
            _ => &[],
        };
        cells.iter().map(|(x, z)| Cell(*x, *z)).collect()
    }

    /// The gym and Elite Four census: each leader stands at FireRed's cell facing south; every cell FireRed lets one walk on foot is
    /// drawn as floor (a pool cell as water), the leader stands on floor, and a path over that floor runs from a way in to the cell
    /// before the leader (the warps inside a room count as steps, FireRed's Saffron).
    /// The gym census's one rule, for one leader's room and its plan: the faults named as lines (none for a room as FireRed has it).
    fn leader_room_faults(m: &Map, p: &Plan, source: &str, who: &str, x: i32, y: i32) -> Vec<String> {
        let mut bad: Vec<String> = Vec::new();
        // The world as imported holds every object, the ones a flag hides too (Giovanni, until the badges); `World::load` drops those.
        let raw: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(crate::game_data("world.json")).unwrap()).unwrap();
        let entry = raw["maps"].as_array().unwrap().iter().find(|e| e["source"] == source).unwrap();
        let leader = entry["npcs"]
            .as_array()
            .unwrap()
            .iter()
            .find(|n| n["at"] == serde_json::json!([x, y]) && (who.is_empty() || n["script"].as_str().unwrap().ends_with(&format!("_{who}"))))
            .unwrap_or_else(|| panic!("{source}: nobody at {x},{y}"));
        if leader["movement"] != "MOVEMENT_TYPE_FACE_DOWN" {
            bad.push(format!("{source}: {who} faces {}", leader["movement"]));
        }
        // Drawn floor under every cell FireRed lets one walk.
        let mut undrawn = Vec::new();
        let under_a_piece = |c: Cell| p.pieces.iter().any(|q| q.cells.contains(&c));
        for z in 0..m.height() as i32 {
            for xx in 0..m.width() as i32 {
                let c = Cell(xx, z);
                if m.terrain_walkable(c) && !p.floor.contains(&c) && !(m.water(c) && p.water.contains(&c)) && !under_a_piece(c) && !(sealed(m, c) && p.walls.iter().any(|b| b.rect == Rect::of_cell(c))) {
                    undrawn.push((xx, z));
                }
            }
        }
        if !undrawn.is_empty() {
            bad.push(format!("{source}: walkable cells with no floor drawn: {undrawn:?}"));
        }
        // And no bare floor where FireRed blocks: a blocked cell with floor drawn holds a piece or a wall. (A room the builder does not
        // make yet is drawn from FireRed's own cells, block for block, so there is nothing to compare.)
        let bare: Vec<(i32, i32)> = p
            .floor
            .iter()
            .filter(|c| built(m) && !m.terrain_walkable(**c) && !crate::gym_gates::draws(m, **c) && !under_a_piece(**c) && !p.walls.iter().any(|b| b.rect.covers(**c) > 0.0) && !p.unseen.contains(c))
            .map(|c| (c.0, c.1))
            .collect();
        if !bare.is_empty() {
            bad.push(format!("{source}: floor drawn where FireRed blocks, with nothing on it: {bare:?}"));
        }
        if !p.floor.contains(&Cell(x, y)) || p.water.contains(&Cell(x, y)) {
            bad.push(format!("{source}: the leader's cell {x},{y} is not drawn as floor"));
        }
        // A way from a way in to the cell before the leader, on foot, over floor.
        let front = Cell(x, y + 1);
        let shut = gates(source);
        let steppable = |c: Cell| (m.terrain_walkable(c) || shut.contains(&c)) && !m.water(c) && p.floor.contains(&c) && !m.npcs.iter().any(|n| n.at == c && c != front);
        let mut seen: std::collections::HashSet<Cell> = Default::default();
        let mut todo: Vec<Cell> = m.warps.iter().filter(|k| k.map != m.id).map(|k| k.at).collect();
        let mut reached = false;
        while let Some(c) = todo.pop() {
            if !seen.insert(c) {
                continue;
            }
            if c == front {
                reached = true;
                break;
            }
            for d in [Cell(0, 1), Cell(0, -1), Cell(1, 0), Cell(-1, 0)] {
                let n = c.offset(d);
                if steppable(n) {
                    todo.push(n);
                }
            }
            for k in m.warps.iter().filter(|k| k.map == m.id && k.at == c) {
                todo.push(k.to);
            }
        }
        if !reached {
            bad.push(format!("{source}: no way over drawn floor from the door to {}, {} (before {})", front.0, front.1, if who.is_empty() { "the champion" } else { who }));
        }
        bad
    }

    /// 0.20.0 rooms-kanto-rest: FireRed's collision decides wall or floor, not the metatile's picture. In every built room, an open cell the
    /// kind table calls wall or void is floor with no wall box, and a blocked cell it calls floor is a wall box. Only the Power Plant (MB_CAVE:
    /// every cell a fixture, named by its metatile) has such cells: these 22 and 34, exactly. Cinnabar's Gym, whose quiz gates are named
    /// gate and drawn by gym_gates from the cells now, is a room.
    #[test]
    fn firereds_collision_decides_wall_or_floor() {
        const OPEN_WALL: [(i32, i32); 22] = [
            (1, 3), (9, 3), (11, 3), (21, 3), (32, 3), (22, 5), (25, 5), (13, 6), (16, 6), (3, 7), (6, 7), (22, 13), (25, 13), (38, 13), (41, 13),
            (4, 19), (4, 23), (14, 23), (5, 28), (16, 28), (13, 33), (16, 33),
        ];
        const BLOCKED_FLOOR: [(i32, i32); 34] = [
            (20, 5), (18, 6), (19, 6), (20, 6), (10, 7), (10, 13), (11, 13), (13, 13), (30, 13), (45, 13), (46, 13), (47, 13), (20, 18), (30, 18),
            (1, 19), (10, 23), (20, 27), (9, 28), (10, 28), (10, 33), (24, 33), (25, 33), (34, 33), (40, 33), (41, 33), (42, 33), (43, 33), (44, 33),
            (45, 33), (46, 33), (47, 33), (4, 39), (5, 39), (6, 39),
        ];
        let w = world();
        let rooms_built = built_maps(&w);
        assert!(rooms_built.iter().any(|m| m.source == "PowerPlant"), "the Power Plant is built");
        for m in rooms_built {
            let p = plan(m);
            let (mut open_wall, mut blocked_floor) = (Vec::new(), Vec::new());
            for z in 0..m.height() as i32 {
                for x in 0..m.width() as i32 {
                    let c = Cell(x, z);
                    let CellKind::Kind(n) = cell_kind(m, c) else { continue };
                    let walled = p.walls.iter().any(|b| b.rect == Rect::of_cell(c));
                    if m.shipped_walkable(c) && matches!(n.as_str(), "wall" | "void") {
                        assert!(!walled && p.floor.contains(&c), "{} {c:?}: open, called {n}: floor, no wall", m.source);
                        open_wall.push((x, z));
                    }
                    if !m.shipped_walkable(c) && n == "floor" {
                        assert!(walled, "{} {c:?}: blocked, called floor: a wall box", m.source);
                        blocked_floor.push((x, z));
                    }
                }
            }
            if m.source == "PowerPlant" {
                assert_eq!(open_wall, OPEN_WALL, "the Power Plant's open cells called wall");
                assert_eq!(blocked_floor, BLOCKED_FLOOR, "the Power Plant's blocked cells called floor");
            } else {
                assert!(open_wall.is_empty() && blocked_floor.is_empty(), "{}: {open_wall:?} {blocked_floor:?}", m.source);
            }
        }
        let gym = w.maps.iter().find(|m| m.source == "CinnabarIsland_Gym").unwrap();
        for (x, z) in [(5, 9), (6, 9), (17, 9), (18, 9), (26, 9), (27, 9), (17, 16), (18, 16), (5, 17), (6, 17)] {
            assert_eq!(cell_kind(gym, Cell(x, z)), CellKind::Kind("gate".to_string()), "Cinnabar's quiz gate cell {x},{z}");
        }
        // The gates are drawn by gym_gates from the cells now (a gate opens with its quiz), so the room has no unclear cell and is listed.
        assert!(plan(gym).complete() && room(gym).is_some(), "Cinnabar's Gym is a room: its gates are drawn by gym_gates (missing {:?}, unclear {:?})", plan(gym).missing, plan(gym).unclear);
    }

    /// rooms-gate-counter-cells-hand-kinds: FireRed's behaviour names a counter. Every MB_COUNTER cell of every indoor map (but one a
    /// corrections row names) is kind counter; the cells whose metatile the kind table calls something else (by its picture: the Celadon
    /// Department Store's, the Trainer Tower lobby's) are these 21, exactly; and the Saffron gates have no corrections row naming a kind.
    /// (BUG-a9d0ae7c: the gatehouse counter's own metatiles are counter in the table, so its 62 cells here, called wall, are gone.)
    #[test]
    fn mb_counter_names_a_counter() {
        let expected: &[(&str, &[(i32, i32)])] = &[
            ("CeladonCity_DepartmentStore_1F", &[(3, 8), (9, 8), (3, 9), (9, 9), (3, 10)]),
            ("CeladonCity_DepartmentStore_2F", &[(2, 7)]),
            ("CeladonCity_DepartmentStore_3F", &[(8, 8), (12, 8), (8, 9), (12, 9), (8, 10)]),
            ("CeladonCity_DepartmentStore_4F", &[(7, 12), (7, 13)]),
            // (the lobby's red reception counters are counters now, frdraw TrainerTower_Lobby: rows 5 to 7)
            ("TrainerTower_Lobby", &[(8, 8), (10, 8)]),
        ];
        let w = world();
        let mut not_table: Vec<(&str, Vec<(i32, i32)>)> = Vec::new();
        for m in w.maps.iter().filter(|m| m.indoor) {
            let mut cells = Vec::new();
            for z in 0..m.height() as i32 {
                for x in 0..m.width() as i32 {
                    let c = Cell(x, z);
                    if m.behavior(c) != crate::MB_COUNTER || rooms().corrections.iter().any(|k| k.map == m.source && k.at == c && k.kind.is_some()) {
                        continue;
                    }
                    assert_eq!(cell_kind(m, c), CellKind::Kind("counter".to_string()), "{} {c:?}: MB_COUNTER", m.source);
                    if kinds().by_metatile.get(&metatile(m, c)).map(String::as_str) != Some("counter") {
                        cells.push((x, z));
                    }
                }
            }
            if !cells.is_empty() {
                not_table.push((m.source.as_str(), cells));
            }
        }
        not_table.sort();
        let expected: Vec<(&str, Vec<(i32, i32)>)> = expected.iter().map(|(m, c)| (*m, c.to_vec())).collect();
        assert_eq!(not_table, expected, "the MB_COUNTER cells the kind table does not call counter");
        for gate in ["Route5_SouthEntrance", "Route6_NorthEntrance"] {
            assert!(!rooms().corrections.iter().any(|k| k.map == gate && k.kind.is_some()), "{gate}: no hand row names a kind");
        }
    }

    /// BUG-a9d0ae7c: a gatehouse's counter (GenericBuilding2) is counter from end to end and round its corners: its ends 2a4 and 2a6, its
    /// upright run 28d and its corners 294, 296, 29c and 29e, each of whose 120 cells in the 13 gatehouses that draw them stands beside
    /// another piece of the counter. The kind table called them wall, so the Underground Path entrances' two C-shaped counters round the
    /// stairwell stood as plain blocks in the room's wall picture (four cream blocks, two on each side), and the Route 7 and Route 8 gates'
    /// counters ended in a wall box at each end. Each is now a cell of a counter piece, and no wall box stands on it.
    #[test]
    fn a_gatehouse_counter_is_counter_to_its_ends_and_round_its_corners() {
        const COUNTER: [u16; 7] = [0x28d, 0x294, 0x296, 0x29c, 0x29e, 0x2a4, 0x2a6];
        let w = world();
        let mut seen = 0;
        for m in w.maps.iter().filter(|m| m.indoor && m.tilesets.iter().any(|t| t == "secondary/generic_building_2")) {
            let p = plan(m);
            let walls: std::collections::HashSet<Cell> = p.walls.iter().map(|b| Cell(b.rect.centre()[0].round() as i32, b.rect.centre()[1].round() as i32)).collect();
            let counter: std::collections::HashSet<Cell> = p.pieces.iter().filter(|q| q.kind == "counter").flat_map(|q| q.cells.iter().copied()).collect();
            for z in 0..m.height() as i32 {
                for x in 0..m.width() as i32 {
                    let c = Cell(x, z);
                    if !COUNTER.contains(&(m.cell(c) & 0x3ff)) {
                        continue;
                    }
                    seen += 1;
                    assert_eq!(cell_kind(m, c), CellKind::Kind("counter".to_string()), "{} {c:?}", m.source);
                    assert!(counter.contains(&c) && !walls.contains(&c), "{} {c:?}: a cell of a counter piece, with no wall box on it", m.source);
                }
            }
        }
        assert_eq!(seen, 120, "the cells of the counter's ends, upright run and corners");
        // The Underground Path's east entrance: each C round the stairwell is counter, its middle no longer the one counter cell.
        let up = w.maps.iter().find(|m| m.source == "UndergroundPath_EastEntrance").unwrap();
        let mut cells: Vec<Cell> = plan(up).pieces.iter().filter(|q| q.kind == "counter").flat_map(|q| q.cells.iter().copied()).collect();
        cells.sort_by_key(|c| (c.0, c.1));
        let want: Vec<Cell> = [(2, 3), (2, 4), (2, 5), (2, 6), (3, 3), (3, 6), (9, 3), (9, 6), (10, 3), (10, 4), (10, 5), (10, 6)].map(|(x, z)| Cell(x, z)).to_vec();
        assert_eq!(cells, want, "the two C-shaped counters");
        // Route 7's gate: each of its two counters is one run of nine cells, from its end at x 2 to its end at x 10.
        let gate = w.maps.iter().find(|m| m.source == "Route7_EastEntrance").unwrap();
        let runs: Vec<Vec<Cell>> = plan(gate).pieces.iter().filter(|q| q.kind == "counter").map(|q| q.cells.clone()).collect();
        assert_eq!(runs, [3, 7].map(|z| (2..=10).map(|x| Cell(x, z)).collect::<Vec<_>>()).to_vec(), "Route 7's counters");
    }

    #[test]
    fn the_gyms_and_the_elite_four_stand_and_draw_where_firered_has_them() {
        let w = world();
        let mut bad: Vec<String> = Vec::new();
        for (source, who, x, y) in LEADER_ROOMS {
            let m = w.maps.iter().find(|m| m.source == source).unwrap();
            bad.extend(leader_room_faults(m, &plan(m), source, who, x, y));
        }
        assert!(bad.is_empty(), "{bad:#?}");
    }

    /// W10 (the gym census's two cases): Brock's gym, as built, has no fault; the same gym with the floor under its leader taken away has some.
    #[test]
    fn the_gym_census_says_zero_for_a_good_room_and_more_for_a_bad_one() {
        let w = world();
        let (source, who, x, y) = LEADER_ROOMS[0];
        let m = w.maps.iter().find(|m| m.source == source).unwrap();
        let good = plan(m);
        let faults = leader_room_faults(m, &good, source, who, x, y);
        assert!(faults.is_empty(), "a gym known good: {faults:#?}");
        let mut bad = good.clone();
        bad.floor.retain(|c| *c != Cell(x, y));
        assert!(!leader_room_faults(m, &bad, source, who, x, y).is_empty(), "the leader's cell has no floor: the census must say so");
    }

    /// RC-27: the burgled house's hole in the wall carries no doormat (a bare way through), and the ransacked bookcase's cells
    /// beyond the three along the wall are things on the floor, never more bookcases.
    #[test]
    fn the_burgled_houses_hole_is_bare_and_its_bookcases_fit_the_wall() {
        let w = world();
        let m = w.maps.iter().find(|m| m.source == "CeruleanCity_House2").unwrap();
        let bare = &room(m).unwrap().bare;
        assert_eq!(bare, &[Cell(4, 1)]);
        assert!(m.warps.iter().any(|x| x.at == Cell(4, 1)), "the bare cell is a way through");
        let p = plan(m);
        let shelves: usize = p.pieces.iter().filter(|q| q.kind == "bookshelf").map(|q| q.cells.len()).sum();
        assert_eq!(shelves, 3, "the bookcases are the three cells along the wall");
        assert!(p.pieces.iter().any(|q| q.kind == "boxes"), "the rest of the heap is boxes");
    }

    /// 0.17.1: the story shuts the Elite Four's way in and opens the door behind the player by `setmetatile` (metatiles 29d..2a7 and 28e,
    /// blocked): a room with those cells is still fully named, so it stays built (it fell back to blocks while they had no row).
    #[test]
    fn the_metatiles_a_league_script_sets_are_named() {
        let w = world();
        let mut m = w.maps.iter().find(|m| m.source == "PokemonLeague_LoreleisRoom").unwrap().clone();
        assert!(built(&m));
        let width = m.width();
        for (i, id) in [0x29d_u16, 0x29e, 0x29f, 0x2a5, 0x2a6, 0x2a7, 0x28e].into_iter().enumerate() {
            let at = (m.height() - 1) * width + i;
            m.cells[at] = (m.cells[at] & !0x3ff) | id | (1 << 10);
        }
        assert!(plan(&m).missing.is_empty(), "every set metatile has a row: {:?}", plan(&m).missing);
        assert!(built(&m));
    }

    /// The foot FireRed draws under a blocked thing (the Pokemon Mansion's machines, the Centers' 2F network machine) is no second thing: no walked
    /// piece stands right under a blocked cell of its own kind.
    #[test]
    fn the_foot_of_a_blocked_thing_is_no_second_piece() {
        let w = world();
        let mut wrong = Vec::new();
        for r in &rooms().rooms {
            let Some(m) = w.maps.iter().find(|m| m.source == r.map) else { continue };
            for p in plan(m).pieces.iter().filter(|p| p.kind.starts_with(WALKED)) {
                for &c in &p.cells {
                    let above = Cell(c.0, c.1 - 1);
                    let named = |c: Cell| kinds().by_metatile.get(&metatile(m, c)).cloned();
                    if m.in_bounds(above) && !m.shipped_walkable(above) && named(c).is_some_and(|n| under_its_own(&n, named(above).as_deref())) {
                        wrong.push((r.map.clone(), p.kind.clone(), c));
                    }
                }
            }
        }
        assert!(rooms().rooms.iter().filter_map(|r| w.maps.iter().find(|m| m.source == r.map)).all(|m| plan(m).pieces.iter().all(|p| p.kind != "walked network machine" && p.kind != "walked machine")),
            "a Center 2F's corner and a Mansion cabinet's foot are no machine");
        assert!(wrong.is_empty(), "{} walked cells are feet: {:?}", wrong.len(), &wrong[..wrong.len().min(12)]);
    }

    /// rooms-read-c: FireRed draws the Copycat's computer facing the player with its monitor standing into the wall row, and no shelf
    /// there: the computer and the desk beside it have the back wall behind them and face south.
    #[test]
    fn the_copycats_computer_faces_the_player_and_no_shelf_hangs_over_it() {
        let w = world();
        let m = w.maps.iter().find(|m| m.source == "SaffronCity_CopycatsHouse_2F").unwrap();
        let p = plan(m);
        assert!(!p.pieces.iter().any(|q| q.kind == "shelf"), "a shelf FireRed does not draw");
        for kind in ["PC", "desk"] {
            let q = p.pieces.iter().find(|q| q.kind == kind).unwrap();
            assert_eq!(q.front, Side::South, "{kind}");
        }
    }

    /// rooms-read-c: FireRed draws the chairs at these tables with their backs, as in every other house: chairs, turned to the table.
    #[test]
    fn the_six_houses_blue_chairs_are_chairs_turned_to_their_table() {
        let w = world();
        for source in ["PalletTown_PlayersHouse_1F", "PalletTown_RivalsHouse", "ViridianCity_House", "Route2_House", "PewterCity_House1", "PewterCity_House2"] {
            let m = w.maps.iter().find(|m| m.source == source).unwrap();
            let p = plan(m);
            let table = p.pieces.iter().find(|q| q.kind == "table").unwrap();
            let chairs: Vec<&Piece> = p.pieces.iter().filter(|q| q.kind == "walked chair").collect();
            assert_eq!(chairs.len(), 4, "{source}");
            for q in chairs {
                let want = if table.cells.iter().all(|c| c.0 > q.cells[0].0) { Side::East } else { Side::West };
                assert_eq!(q.front, want, "{source} {:?}", q.cells[0]);
            }
        }
    }

    /// rooms-read-c: the seats of the Cinnabar Lab's entrance are FireRed's square cushions, the Pokemon Centers' stools, not chairs with backs.
    #[test]
    fn the_labs_cushion_seats_are_stools() {
        let w = world();
        let m = w.maps.iter().find(|m| m.source == "CinnabarIsland_PokemonLab_Entrance").unwrap();
        let p = plan(m);
        let at = |c: Cell| p.pieces.iter().find(|q| q.cells == vec![c]).map(|q| q.kind.as_str());
        assert_eq!([at(Cell(6, 4)), at(Cell(5, 6))], [Some("walked blue stool"); 2]);
        assert_eq!([at(Cell(6, 5)), at(Cell(4, 6))], [Some("walked yellow stool"); 2]);
    }

    /// rooms-read-c: FireRed's side armchairs in the Fan Clubs are two cells long with a sitter on each: one piece over both, turned to the table.
    #[test]
    fn the_fan_clubs_side_armchairs_cover_both_their_cells() {
        let w = world();
        for (source, rows) in [("VermilionCity_PokemonFanClub", vec![5]), ("SaffronCity_PokemonTrainerFanClub", vec![4, 12])] {
            let m = w.maps.iter().find(|m| m.source == source).unwrap();
            let p = plan(m);
            let xs = if source == "VermilionCity_PokemonFanClub" { [4, 7] } else { [3, 7] };
            for z in &rows {
                for (x, side) in [(xs[0], Side::East), (xs[1], Side::West)] {
                    let q = p.pieces.iter().find(|q| q.cells.contains(&Cell(x, *z))).unwrap_or_else(|| panic!("{source} ({x}, {z}): no piece"));
                    assert_eq!((q.kind.as_str(), q.cells.clone(), q.front), ("walked sofa", vec![Cell(x, *z), Cell(x, *z + 1)], side), "{source}");
                }
            }
        }
    }

    /// rooms-read-c: the microscope on its stand, which FireRed shows in the Cinnabar Lab's research room and a Three Island house, is a thing of its own.
    #[test]
    fn a_microscope_stands_where_firered_shows_one() {
        let w = world();
        for (source, at) in [("CinnabarIsland_PokemonLab_ResearchRoom", Cell(6, 1)), ("ThreeIsland_House1", Cell(2, 1))] {
            let m = w.maps.iter().find(|m| m.source == source).unwrap();
            let q = plan(m).pieces.iter().find(|q| q.cells == vec![at]).map(|q| q.kind.clone());
            assert_eq!(q.as_deref(), Some("microscope"), "{source}");
        }
    }

    /// RC-11n: a piece with FireRed's own event faces the player who uses it.
    #[test]
    fn a_piece_with_an_event_faces_the_player_who_uses_it() {
        let w = world();
        let mut m = w.maps.iter().find(|m| m.source == "PalletTown_PlayersHouse_2F").unwrap().clone();
        // The bed (free-standing) given an event read facing west: it faces east, back at the player.
        m.signs.push(crate::Sign { at: Cell(2, 6), lines: vec![], script: String::new(), facing: Some("west".into()) });
        assert_eq!(plan(&m).pieces.iter().find(|q| q.kind == "bed").unwrap().front, Side::East);
        m.signs.last_mut().unwrap().facing = Some("north".into());
        assert_eq!(plan(&m).pieces.iter().find(|q| q.kind == "bed").unwrap().front, Side::South);
    }

    /// RC-11n: a free-standing piece with no facing of its own faces the room's entrance; a TV faces south.
    #[test]
    fn a_free_standing_piece_faces_the_entrance_and_a_tv_south() {
        let w = world();
        let m = w.maps.iter().find(|m| m.source == "PalletTown_PlayersHouse_2F").unwrap();
        let p = plan(m);
        assert_eq!(p.pieces.iter().find(|q| q.kind == "TV").unwrap().front, Side::South);
        assert_eq!(p.pieces.iter().find(|q| q.kind == "bed").unwrap().front, Side::East, "toward the stairs, the way in");
    }

    /// V-8 (C-2): a new game starts where FireRed's does: Red's room, tile (6, 6), facing south, on an open cell.
    #[test]
    fn a_new_game_starts_in_reds_room() {
        let w = world();
        let intro = crate::intro::Intro::load(&crate::game_data("intro.json")).unwrap();
        let g = crate::Game::new_game(&w, &intro);
        let m = w.map(&g.map);
        assert_eq!((m.source.as_str(), g.position, g.facing), ("PalletTown_PlayersHouse_2F", Cell(6, 6), crate::SOUTH));
        assert!(m.terrain_walkable(g.position));
        assert!(built(m), "the first room a player sees is a built room");
    }

    /// BL-3269, BL-3277: a piece's surface where a thing lies, in the piece's own frame, whichever side the piece faces.
    #[test]
    fn a_things_rest_is_the_pieces_top_where_it_lies() {
        // A machine's top: a back panel (0.9) and a tray falling toward the front (0.6 at the front row), 4 wide, 3 deep.
        let tops = Tops { nx: 4, nz: 3, h: vec![0.9, 0.9, 0.9, 0.9, 0.75, 0.75, 0.75, 0.75, 0.6, 0.6, 0.6, 0.6] };
        assert_eq!(Tops::from_json(&serde_json::json!({"nx": 4, "nz": 3, "h": tops.h})), Some(tops.clone()));
        assert_eq!(Tops::from_json(&serde_json::json!({"nx": 4, "nz": 3, "h": [1.0]})), None);
        let rect = Rect { lo: [3., 1.], hi: [5., 2.] };
        // Facing south, the front is the larger z: near the back the panel's height, near the front the tray's.
        let (u, v) = piece_uv(&rect, Side::South, [4., 1.05]);
        assert!((u - 0.5).abs() < 1e-5 && v < 0.1 && (tops.at(u, v) - 0.9).abs() < 0.02, "{u} {v}");
        let (u, v) = piece_uv(&rect, Side::South, [4., 1.95]);
        assert!(v > 0.9 && (tops.at(u, v) - 0.6).abs() < 0.02, "{u} {v}");
        // Facing north, the same piece turned: the front is the smaller z, and left to right runs the other way.
        let (_, v) = piece_uv(&rect, Side::North, [4., 1.05]);
        assert!(v > 0.9);
        let (u0, _) = piece_uv(&rect, Side::North, [3.1, 1.5]);
        let (u1, _) = piece_uv(&rect, Side::South, [3.1, 1.5]);
        assert!((u0 - 0.95).abs() < 0.01 && (u1 - 0.05).abs() < 0.01, "{u0} {u1}");
        // Facing east (a machine on the west wall): the front is the larger x, the extents swap.
        let tall = Rect { lo: [1., 3.], hi: [2., 5.] };
        let (u, v) = piece_uv(&tall, Side::East, [1.95, 4.]);
        assert!((u - 0.5).abs() < 1e-5 && v > 0.9, "{u} {v}");
        let (u, v) = piece_uv(&tall, Side::East, [1.5, 3.05]);
        assert!(v > 0.4 && v < 0.6 && u > 0.9, "{u} {v}");
    }

    /// BL-3184: what the things FireRed places in rooms lie on: OAK's three balls and the town map of the rival's house, by the
    /// room's own plan (the cells' pieces, printed for the record).
    #[test]
    fn things_in_rooms_rest_on_the_furniture_of_their_cell() {
        let w = world();
        let plan_of = |source: &str| {
            let m = w.maps.iter().find(|m| m.source == source).unwrap();
            (m, plan(m))
        };
        let (lab, lab_plan) = plan_of("PalletTown_ProfessorOaksLab");
        for x in 8..=10 {
            let on = surface_at(&lab_plan, Cell(x, 4)).map(|q| (q.kind.as_str(), q.cells.len()));
            println!("lab ball cell ({x},4): {on:?}");
            assert_eq!(on.map(|o| o.0), Some("table"), "OAK's three balls lie on his table");
        }
        assert_eq!(lab.source, "PalletTown_ProfessorOaksLab");
        let (rival, p) = plan_of("PalletTown_RivalsHouse");
        let map = Some(Cell(6, 4)).filter(|_| rival.source == "PalletTown_RivalsHouse");
        println!("rival's town map object at {map:?}: surface {:?}, a town map beside: {}", map.and_then(|c| surface_at(&p, c)).map(|q| &q.kind), map.is_some_and(|c| has_beside(&p, "town map", c)));
        println!("rival's house pieces: {:?}", p.pieces.iter().map(|q| (&q.kind, q.cells.first())).collect::<Vec<_>>());
        let (_, p) = plan_of("PewterCity_Museum_1F");
        println!("museum amber cell (22,3): {:?}", surface_at(&p, Cell(22, 3)).map(|q| &q.kind));
        // The rule itself: a piece of the kind on the cell or beside it, and not two cells away.
        let piece = lab_plan.pieces.iter().find(|q| q.class == Class::Piece).unwrap();
        let (cell, far) = (piece.cells[0], Cell(piece.cells[0].0 + 40, piece.cells[0].1));
        assert!(has_beside(&lab_plan, &piece.kind, cell) && !has_beside(&lab_plan, &piece.kind, far) && surface_at(&lab_plan, cell).is_some());
    }

    /// BUG-66a5e4aa: the cupboard kind repeats (as the shelf's Let's Go parts it wears do), and a released room's cupboard is laid as shipped:
    /// `laid_whole` is the only place a repeating kind changes a released room's piece (its plan is kept, RC-24), and it asks for a thing of
    /// FireRed's on the piece's cells. None of the released rooms that have a cupboard has one, so no cupboard of theirs changes.
    #[test]
    fn the_cupboard_repeats_and_no_released_rooms_cupboard_is_laid_whole() {
        assert!(kinds().kinds.get("cupboard").is_some_and(|k| k.repeat), "the cupboard kind repeats");
        let mut w = world();
        let (data, core) = (crate::actors::Data::source(), crate::core::Data::source());
        let state = crate::core::State::new(&core, 42, 1234);
        let released: Vec<String> = rooms().rooms.iter().filter(|r| r.released).map(|r| r.map.clone()).collect();
        for id in w.maps.iter().filter(|m| released.contains(&m.source)).map(|m| m.id.clone()).collect::<Vec<_>>() {
            let mut actors = crate::actors::Actors::default();
            actors.load(&data, &id, &state, &[]).unwrap();
            actors.sync(&mut w, &state);
        }
        let people = crate::people_models::table();
        let mut with_cupboard = 0;
        for m in w.maps.iter().filter(|m| released.contains(&m.source)) {
            let cupboards: Vec<_> = plan(m).pieces.into_iter().filter(|p| p.kind == "cupboard").collect();
            if cupboards.is_empty() {
                continue;
            }
            with_cupboard += 1;
            for p in &cupboards {
                let on: Vec<_> = m.npcs.iter().filter(|n| !n.invisible && p.cells.contains(&n.at) && !people.is_person(&n.graphics)).map(|n| n.at).collect();
                assert!(on.is_empty(), "{}: a thing of FireRed's stands on the cupboard at {:?}: laid_whole could change it", m.source, on);
            }
        }
        assert_eq!(with_cupboard, 10, "the released rooms that have a cupboard");
    }

    /// room-low-blocks (c): a roof is no room of walls: every wall cell of the Trainer Tower's and the Celadon roofs is a parapet, none is full height or a ledge.
    #[test]
    fn a_roof_has_parapets_only() {
        let w = world();
        for source in ["TrainerTower_Roof", "CeladonCity_DepartmentStore_Roof", "CeladonCity_Condominiums_Roof"] {
            let m = w.maps.iter().find(|m| m.source == source).unwrap_or_else(|| panic!("no {source}"));
            assert!(room(m).is_some_and(|r| r.roof), "{source} is flagged a roof");
            let p = plan(m);
            assert!(!p.walls.is_empty());
            assert!(p.walls.iter().all(|b| b.height <= WALL_LOW + 1e-6), "{source}: {:?}", p.walls.iter().map(|b| b.height).fold(0f32, f32::max));
        }
        let other = w.maps.iter().find(|m| m.source == "PalletTown_PlayersHouse_2F").unwrap();
        assert!(!room(other).unwrap().roof && plan(other).walls.iter().any(|b| b.height == WALL_HIGH), "an ordinary room keeps its full walls");
    }
    /// room-low-blocks (b): a foot row's run of ledge cells that goes whole from one wall to the next, with no piece, no doorway and no gap, stands
    /// forward as a wall (no ledge); a run with a gap (a piece's cell) or a doorway in it, or one that ends on the room, keeps its ledge.
    #[test]
    fn a_whole_straight_run_of_the_foot_row_has_no_ledge_and_a_run_with_a_piece_in_it_keeps_it() {
        // row 1: x 0 and 9 are the corners (walls under walls: not foot); 1..=8 are foot cells; the cell at `gap` is a piece's (not band).
        let foot_cells = |gap: Option<i32>, door: Option<i32>| {
            let cells: Vec<Cell> = (0..10).map(|x| Cell(x, 1)).collect();
            let foot = move |c: Cell| c.1 == 1 && (1..=8).contains(&c.0);
            let band = move |c: Cell| c.1 == 1 && Some(c.0) != gap;
            let opening = move |c: Cell| Some(c.0) == door && c.1 == 1;
            let in_bounds = |c: Cell| (0..10).contains(&c.0) && (0..4).contains(&c.1);
            whole_foot_runs(&cells, &foot, &band, &opening, &in_bounds)
        };
        assert_eq!(foot_cells(None, None).len(), 8, "corner to corner with nothing in it: all eight cells stand forward");
        assert!(foot_cells(Some(4), None).is_empty(), "a piece in the run: its two halves keep the ledge (a piece ends each of them)");
        assert!(foot_cells(None, Some(4)).is_empty(), "a doorway in the run");
    }
    /// room-low-blocks (a): the first steps of a stairs are one block to a run, as wide as the run.
    #[test]
    fn the_first_steps_are_one_block_to_a_run() {
        let runs = step_runs(&[Cell(5, 3), Cell(4, 3), Cell(9, 3), Cell(4, 5)]);
        assert_eq!(runs.len(), 3, "{runs:?}");
        assert_eq!(runs[0].lo, [3.5, 2.5]);
        assert_eq!(runs[0].hi, [5.5, 3.5], "two cells side by side: one block two wide, no gap");
    }

    /// Red's room, read against FireRed's own picture (research/furniture-work/rooms/PalletTown_PlayersHouse_2F.png).
    #[test]
    fn reds_room_has_its_pieces_where_firered_has_them() {
        let w = world();
        let m = w.maps.iter().find(|m| m.source == "PalletTown_PlayersHouse_2F").unwrap();
        let p = plan(m);
        let find = |k: &str| p.pieces.iter().find(|q| q.kind == k).unwrap_or_else(|| panic!("no {k}: {:?}", p.pieces.iter().map(|q| &q.kind).collect::<Vec<_>>()));
        let bed = find("bed");
        assert_eq!(bed.cells, vec![Cell(2, 4), Cell(2, 5), Cell(2, 6)]);
        assert!(bed.stand);
        assert_eq!(find("PC").cells, vec![Cell(1, 1)], "the PC stands on its own cell; its top is the wall's");
        assert_eq!(find("PC").front, Side::South);
        assert_eq!(find("bookshelf").cells, vec![Cell(4, 1), Cell(5, 1)]);
        assert_eq!(find("TV").cells, vec![Cell(6, 4)]);
        assert_eq!(find("TV").front, Side::South);
        let stairs = find("stairs down");
        assert_eq!(stairs.cells, vec![Cell(8, 2), Cell(9, 2), Cell(8, 3), Cell(9, 3)]);
        assert_eq!(stairs.stairs, Some((false, Side::East)), "one steps on from the landing at (10, 2)");
        assert!(!p.floor.contains(&Cell(8, 2)), "the stairwell is a hole in the floor");
        assert!(p.floor.contains(&Cell(10, 2)), "the landing is floor");
        assert_eq!(find("notice").front, Side::South);
        // RC-11g: the back wall is one plane at the far edge of the foot row; a foot-row cell with no piece is the
        // wall's foot, a ledge a quarter of the wall high.
        let face = |x: i32| p.walls.iter().filter(|b| b.height == WALL_HIGH && b.rect.lo[0] < x as f32 && b.rect.hi[0] > x as f32 && b.rect.lo[1] < 1.6).map(|b| b.rect.hi[1]).fold(f32::MIN, f32::max);
        assert_eq!(face(1), 0.5, "behind the PC");
        assert_eq!(face(7), 0.5, "behind the bare wall's foot");
        assert!(p.walls.iter().any(|b| b.height == LEDGE && b.rect.covers(Cell(7, 1)) > 0.99), "the foot's ledge");
        assert_eq!(find("PC").rect.lo[1], 0.5 + INSET, "the PC has its whole cell");
        // RC-14: side walls full height, the near wall low.
        let wall_at = |c: Cell| p.walls.iter().find(|b| b.rect.covers(c) > 0.99).map(|b| b.height);
        assert_eq!(wall_at(Cell(0, 6)), Some(WALL_HIGH));
        assert_eq!(wall_at(Cell(12, 6)), Some(WALL_HIGH), "past the map's east edge");
        assert_eq!(wall_at(Cell(5, 9)), Some(WALL_LOW), "below the last row");
        let h = w.maps.iter().find(|m| m.source == "PalletTown_PlayersHouse_1F").unwrap();
        let p = plan(h);
        assert_eq!(p.openings, vec![Cell(3, 9), Cell(4, 9), Cell(5, 9)], "the front door's opening in the near wall");
        assert_eq!(p.door_mats, vec![vec![Cell(3, 8), Cell(4, 8), Cell(5, 8)]], "one mat as wide as the doorway: its three cells (RC-15)");
        assert_eq!(stair_steps(h, &p), vec![(Cell(10, 2), true)], "the cell that warps up is the stairs' own first step: no mat beside the stairwell (RC-15)");
        // RC-14: the side wall runs to the back wall past the stairs' drawn top, with no gap.
        assert!(p.walls.iter().any(|b| b.height == WALL_HIGH && b.rect.covers(Cell(13, 1)) > 0.99), "the east wall beside the stairs' top");
        // The wall outside the map below the near wall is low too, so the camera behind the player sees in.
        assert!(p.walls.iter().any(|b| b.height == WALL_LOW && b.rect.covers(Cell(6, 10)) > 0.99), "below the near wall");
        assert!(!p.walls.iter().any(|b| b.height == WALL_HIGH && b.rect.covers(Cell(6, 10)) > 0.), "nothing tall below the near wall");
        // RC-15: the rug under the table and the four chairs tucked against it.
        let rug = p.pieces.iter().find(|q| q.kind == "rug").expect("the rug");
        assert_eq!((rug.rect.lo, rug.rect.hi), ([3.5, 2.5], [9.5, 6.5]));
        let seats: Vec<&Piece> = p.pieces.iter().filter(|q| q.kind == "walked chair").collect();
        assert_eq!(seats.len(), 4);
        assert!(seats.iter().all(|q| q.stand && q.class == Class::Cushion && q.rect.covers(q.cells[0]) > 0.7), "a chair one walks on, on its own cell");
        // The window on the foot row hangs on the wall's plane.
        assert_eq!(p.pieces.iter().find(|q| q.kind == "window").unwrap().rect.lo[1], 0.5);
        let up = p.pieces.iter().find(|q| q.kind == "stairs up").unwrap();
        assert_eq!(up.cells, vec![Cell(11, 2), Cell(12, 2)]);
        assert_eq!(up.stairs, Some((true, Side::West)));
        assert_eq!(p.pieces.iter().filter(|q| q.kind == "plant").count(), 2);
        assert_eq!(p.pieces.iter().find(|q| q.kind == "table").unwrap().cells.len(), 4);
    }

    /// BL-3256: every cell drawn as a stairs' way on and off warps, in every built room: nothing that looks like stairs can
    /// be stood on without going down (or up), and every arrival cell is itself a way back. There are two exceptions. An arrival
    /// cell is plain floor (D-1024). So is the cell that is an arrival's only way off (BUG-9267638e, `keeps_arrival_way_off`).
    #[test]
    fn every_cell_of_the_stairs_warps_in_every_room() {
        let w = world();
        let (mut stairs, mut lanes, mut kept) = (0, 0, HashSet::new());
        // D-1024: a cell another map's warp arrives at, or the floor below a down-left stairs landing, is plain floor, not a lane cell
        // (`World::landing_floor`); a FireRed warp among them is the stairs' own cell.
        let arrivals = w.landing_floor();
        for m in w.maps.iter().filter(|m| m.indoor && room(m).is_some()) {
            let p = plan(m);
            if !p.complete() {
                continue;
            }
            for piece in p.pieces.iter().filter(|q| q.stairs.is_some()) {
                let (_, entry) = piece.stairs.unwrap();
                let real = |c: &Cell| m.warps.iter().any(|x| x.at == *c && x.source_index != crate::LANE);
                let open: Vec<Cell> = piece.cells.iter().map(|c| c.offset(entry.step())).filter(|c| !piece.cells.contains(c) && m.terrain_walkable(*c) && (real(c) || !arrivals.get(&m.id).is_some_and(|a| a.contains(c)))).collect();
                // BUG-9267638e: the cells that would be lanes but are an arrival's way off. The lane cells are the open ones with no FireRed warp.
                let would_be: Vec<Cell> = open.iter().copied().filter(|c| !m.warps.iter().any(|x| x.at == *c && x.source_index != crate::LANE)).collect();
                let lane: Vec<Cell> = open.iter().copied().filter(|c| !keeps_arrival_way_off(m, arrivals.get(&m.id), &would_be, *c)).collect();
                kept.extend(open.iter().filter(|c| !lane.contains(c)).map(|c| (m.source.clone(), *c)));
                if !lane.iter().any(|c| m.warps.iter().any(|x| x.at == *c && x.source_index != crate::LANE)) {
                    continue;
                }
                stairs += 1;
                for c in lane {
                    let Some(warp) = m.warps.iter().find(|x| x.at == c) else { panic!("{} {:?}: drawn as the {} but does not warp", m.id, c, piece.kind) };
                    lanes += 1;
                    // Stepping on it from each open side takes the player through; a directional stairs and its lanes only going the stairs'
                    // own way (BUG-d65a974e, `Map::warp_way`): any other way he stands on it, as on FireRed's stairs tile.
                    let way = m.warp_way(warp);
                    let arrived_at = crate::arrival_cell(&w, &warp.map, warp.to).0;
                    for d in [Cell(1, 0), Cell(-1, 0), Cell(0, 1), Cell(0, -1)] {
                        let from = c.offset(Cell(-d.0, -d.1));
                        if !m.terrain_walkable(from) || piece.cells.contains(&from) {
                            continue;
                        }
                        let mut g = crate::Game::new(&w, &m.id);
                        g.position = c;
                        g.facing = d;
                        g.arrive(&w);
                        let want = if way.is_none_or(|way| way == d) { (warp.map.as_str(), arrived_at) } else { (m.id.as_str(), c) };
                        assert_eq!((g.map.as_str(), g.position), want, "{} {:?} from {:?}", m.id, c, from);
                    }
                    // Standing on it, the stairs' own way takes him through, whatever lies beyond (TryArrowWarp).
                    if let Some(way) = way {
                        let mut g = crate::Game::new(&w, &m.id);
                        g.position = c;
                        g.facing = way;
                        g.continuous = true;
                        g.tick(&w, crate::Input { direction: Some(way), run: false, interact: false });
                        assert_eq!((g.map.as_str(), g.position), (warp.map.as_str(), arrived_at), "{} {:?}: the stairs' own way from on it", m.id, c);
                    }
                    // The arrival is symmetric: the cell it leads to warps back.
                    let dest = w.map(&warp.map);
                    assert!(dest.warps.iter().any(|x| x.at == warp.to && x.map == m.id), "{} {:?}: the arrival {:?} does not warp back", m.id, c, warp.to);
                }
            }
        }
        let mut kept: Vec<(String, Cell)> = kept.into_iter().collect();
        kept.sort_by_key(|(s, c)| (s.clone(), c.0, c.1));
        println!("{stairs} stairs, {lanes} lane cells, {} kept as an arrival's way off: {kept:?}", kept.len());
        assert!(stairs >= 2 && lanes >= 3, "{stairs} stairs, {lanes} cells");
        let bedroom = w.maps.iter().find(|m| m.source == "PalletTown_PlayersHouse_2F").unwrap();
        assert!(bedroom.warps.iter().any(|x| x.at == Cell(10, 2)), "the stairwell's own cell warps down");
        assert!(arrivals.get(&bedroom.id).is_some_and(|a| a.contains(&Cell(10, 3))) && !bedroom.warps.iter().any(|x| x.at == Cell(10, 3)), "(10, 3), below the stairs he lands on, is plain floor (D-1024)");
    }

    /// Every pair of stairs (the stairs of one floor whose warp leads to the stairs of another, which lead back) is one going up and one going
    /// down, never both up and never both down (owner 12-07). Found from the world's warps and the drawn plan of both floors.
    #[test]
    fn a_pair_of_stairs_is_one_up_and_one_down() {
        let w = world();
        let drawn = |m: &Map, to: &str| -> Vec<bool> {
            let p = plan(m);
            p.pieces
                .iter()
                .filter(|q| q.stairs.is_some())
                .filter(|q| m.warps.iter().any(|x| x.map == to && q.cells.iter().any(|c| (c.0 - x.at.0).abs() + (c.1 - x.at.1).abs() <= 1)))
                .map(|q| q.stairs.unwrap().0)
                .collect()
        };
        let (mut pairs, mut bad): (usize, Vec<String>) = (0, Vec::new());
        for a in w.maps.iter().filter(|m| m.indoor) {
            for b_id in a.warps.iter().map(|x| x.map.clone()).collect::<std::collections::BTreeSet<_>>() {
                let b = w.map(&b_id);
                if !b.indoor || a.id >= b.id {
                    continue;
                }
                let (up_a, up_b) = (drawn(a, &b.id), drawn(b, &a.id));
                // A pair: each side draws one set of stairs to the other (a floor with two stairs to the same floor is its own case).
                if up_a.len() == 1 && up_b.len() == 1 {
                    pairs += 1;
                    if up_a[0] == up_b[0] {
                        bad.push(format!("{} and {}: both drawn {}", a.id, b.id, if up_a[0] { "up" } else { "down" }));
                    }
                }
            }
        }
        assert!(pairs > 10, "the pairs were found ({pairs})");
        assert!(bad.is_empty(), "{bad:#?}");
    }

    /// The stairs census (owner 12-07, "way too many places have stairs that go upstairs and warp into places that have..."), for one room and
    /// its plan, read from FireRed's warps, one by one (not from `plan`'s own walk over its pieces): every stairs warp (behaviour 0x6A to 0x6F)
    /// leads onto the cells `stairs_warp_leads_onto` names (pokefirered src/field_control_avatar.c IsDirectionalStairWarpMetatileBehavior: 0x6D/0x6F
    /// west, 0x6C/0x6E east; an escalator 0x6A/0x6B from any side), and the stairs piece of the plan on those cells must go the warp's way: up for
    /// 0x6A, 0x6C, 0x6D, down for 0x6B, 0x6E, 0x6F (include/constants/metatile_behaviors.h 82-87; src/field_fadetransition.c 866-890
    /// GetStairsMovementDirection; src/field_effect.c StartEscalatorWarp). It checks the PLAN, not the drawing: the art laid for a stairs piece
    /// (presentation.rs) is the kind's own model whatever the direction (finds underground-entrance-stairs-draw-up, hideout-b1f-17-2-stairs-draw-up).
    /// Returns (the number of planned stairs with a way, the lines of what it cannot judge: a stairs piece no warp leads onto, a stairs warp that
    /// leads onto no stairs piece; the lines of the ones planned against their warp).
    fn stairs_by_their_warps(m: &Map, p: &Plan) -> (usize, Vec<String>, Vec<String>) {
        let (mut undecided, mut bad) = (Vec::<String>::new(), Vec::<String>::new());
        let stairs: Vec<&Piece> = p.pieces.iter().filter(|q| STAIRS.contains(&q.kind.as_str())).collect();
        let decided = stairs.iter().filter(|q| q.stairs.is_some()).count();
        for w in m.warps.iter().filter(|w| w.source_index != LANE) {
            let b = m.behavior(w.at);
            let onto = stairs_warp_leads_onto(w.at, b);
            if onto.is_empty() {
                continue;
            }
            let up = matches!(b, 0x6A | 0x6C | 0x6D);
            let on: Vec<&&Piece> = stairs.iter().filter(|q| q.cells.iter().any(|c| onto.contains(c))).collect();
            if on.is_empty() {
                undecided.push(format!("{} warp at {:?} behaviour {:#04X} to {}: leads onto {:?}, no stairs piece there", m.source, w.at, b, w.map, onto));
            }
            for q in on {
                if q.stairs.map(|(u, _)| u) != Some(up) {
                    bad.push(format!(
                        "{} ({}) plans its {} at {:?} as {:?} (true is up), but FireRed's warp at {:?} (behaviour {:#04X}, to {}) leading onto it goes {}",
                        m.id,
                        m.source,
                        q.kind,
                        q.cells,
                        q.stairs.map(|(u, _)| u),
                        w.at,
                        b,
                        w.map,
                        if up { "up" } else { "down" }
                    ));
                }
            }
        }
        for q in stairs.iter().filter(|q| q.stairs.is_none()) {
            undecided.push(format!("{} {} at {:?}: no FireRed stairs warp leads onto it", m.source, q.kind, q.cells));
        }
        (decided, undecided, bad)
    }

    /// Silph Co 2F (pokefirered data/maps/SilphCo_2F): the warp to 3F at (28, 2) is MB_UP_LEFT_STAIR_WARP (0x6D, taken walking west) and leads onto
    /// the flight at x 26-27; the warp to 1F at (30, 2) is MB_DOWN_RIGHT_STAIR_WARP (0x6E, taken walking east) and leads onto the flight at x 31-32.
    /// The one-wide column between them, (29, 1), has no warp leading onto it: it is the wall under the floor sign (D-1107), no stairs. Each warp is
    /// its flight's step.
    #[test]
    fn silph_co_2f_has_its_up_flight_west_and_its_down_flight_east_by_its_warps() {
        let w = world();
        let m = w.maps.iter().find(|m| m.source == "SilphCo_2F").expect("SilphCo_2F");
        assert_eq!((m.behavior(Cell(28, 2)), m.behavior(Cell(30, 2))), (0x6D, 0x6E));
        let p = plan(m);
        let way_of = |c: Cell| p.pieces.iter().find(|q| q.cells.contains(&c) && STAIRS.contains(&q.kind.as_str())).map(|q| q.stairs.map(|(up, _)| up));
        assert_eq!(way_of(Cell(27, 2)), Some(Some(true)), "the flight west of the 0x6D warp goes up");
        assert_eq!(way_of(Cell(31, 2)), Some(Some(false)), "the flight east of the 0x6E warp goes down");
        assert_eq!(way_of(Cell(29, 1)), None, "the column between them is the wall with the floor sign, no stairs (D-1107)");
        let steps = stair_steps(m, &p);
        assert!(steps.contains(&(Cell(28, 2), true)) && steps.contains(&(Cell(30, 2), false)), "each warp is its flight's step: {steps:?}");
    }

    /// D-1107: on every Silph Co. floor the cell FireRed's floor sign stands on (bg_event SilphCo_<n>F_EventScript_FloorSign, pokefirered
    /// data/maps/SilphCo_<n>F/map.json) is Building metatile 0x271 with 0x269 above it, which draw Silph Co.'s own tiles: the sign plate. The plan
    /// draws it as FireRed does: wall, no stairs piece of any kind on it, and one floor sign hung on the wall's face there, facing the room.
    #[test]
    fn every_silph_co_floor_sign_is_the_wall_with_its_sign_and_no_stairs() {
        let w = world();
        let building = |id: u16| ("primary/building".to_string(), id);
        let mut floors = 0;
        for m in w.maps.iter().filter(|m| m.source.starts_with("SilphCo_") && m.source.ends_with('F')) {
            let sign = m.signs.iter().find(|s| s.script.ends_with("_EventScript_FloorSign")).unwrap_or_else(|| panic!("{}: no floor sign", m.source)).at;
            assert_eq!((metatile(m, sign), metatile(m, Cell(sign.0, sign.1 - 1))), (building(0x271), building(0x269)), "{}: the sign's metatiles", m.source);
            let p = plan(m);
            let on = |c: Cell| p.pieces.iter().filter(|q| q.cells.contains(&c)).map(|q| q.kind.as_str()).collect::<Vec<_>>();
            assert_eq!(on(sign), vec!["floor sign"], "{}: the sign's cell {sign:?} holds the floor sign alone, no stairs", m.source);
            assert!(p.walls.iter().any(|b| b.rect == Rect::of_cell(sign)), "{}: the sign's cell {sign:?} is wall", m.source);
            assert!(!p.floor.contains(&sign), "{}: no floor on the sign's cell {sign:?}", m.source);
            let hung = p.pieces.iter().find(|q| q.kind == "floor sign").unwrap();
            assert_eq!((hung.class, hung.front, hung.cells.clone()), (Class::Wall, Side::South, vec![Cell(sign.0, sign.1 - 1), sign]), "{}", m.source);
            floors += 1;
        }
        assert_eq!(floors, 11, "Silph Co.'s eleven floors");
    }

    /// Every Pokemon Center's 1F escalator (metatiles 2d8 and 2d9, room-kinds.json): the piece is both cells, the one a player steps on to be
    /// carried (its warp, MB_UP_ESCALATOR 0x6A, a walkable cell) as well as the blocked one beside it, one rule for every Center floor; the warp
    /// cell is then no step beside the piece (no slab or mat of its own) and the piece still goes up. A released Center (RC-24) whose shipped
    /// escalator is kept keeps its plan as shipped and is left out here.
    #[test]
    fn a_centers_escalator_covers_both_its_cells_the_warp_cell_included() {
        let w = world();
        let mut centers = 0;
        for m in w.maps.iter().filter(|m| m.source.ends_with("_PokemonCenter_1F") && (!rooms().rooms.iter().any(|r| r.map == m.source && r.released) || rooms().made.iter().any(|(x, k)| *x == m.source && k == "escalator up"))) {
            let p = plan(m);
            // FireRed's own cells say whether a Center has an escalator up: a 0x6A warp. It has a piece exactly then.
            let warps: Vec<Cell> = m.warps.iter().filter(|w| m.behavior(w.at) == 0x6A).map(|w| w.at).collect();
            let piece = p.pieces.iter().find(|q| q.kind == "escalator up");
            if warps.is_empty() {
                assert!(piece.is_none(), "{}: an escalator up piece without a 0x6A warp", m.source);
                continue;
            }
            let q = piece.unwrap_or_else(|| panic!("{}: a 0x6A warp {:?} and no escalator up piece", m.source, warps));
            centers += 1;
            assert!(warps.iter().all(|c| q.cells.contains(c)), "{}: the warp cell {:?} is in the piece {:?}", m.source, warps, q.cells);
            assert_eq!(q.cells.len(), 2, "{}: both metatiles' cells: {:?}", m.source, q.cells);
            assert_eq!(q.stairs.map(|(up, _)| up), Some(true), "{}: it goes up", m.source);
            let steps = stair_steps(m, &p);
            assert!(warps.iter().all(|c| !steps.iter().any(|(s, _)| s == c)), "{}: the covered warp cell is no step beside it: {steps:?}", m.source);
        }
        assert!(centers > 0, "the loop found Centers with an escalator");
    }

    /// A stair warp leads onto the cell on the side it names, never the other: a warp made on Silph Co 2F's (28, 2) with each of the four stair
    /// behaviours decides the flight it points at and leaves the other side's alone.
    #[test]
    fn a_stair_warp_decides_only_the_flight_on_its_own_side() {
        let w = world();
        let m = w.maps.iter().find(|m| m.source == "SilphCo_2F").expect("SilphCo_2F");
        assert_eq!(stairs_warp_leads_onto(Cell(28, 2), 0x6D), vec![Cell(27, 2)]);
        assert_eq!(stairs_warp_leads_onto(Cell(28, 2), 0x6C), vec![Cell(29, 2)]);
        assert_eq!(stairs_warp_leads_onto(Cell(30, 2), 0x6E), vec![Cell(31, 2)]);
        assert_eq!(stairs_warp_leads_onto(Cell(30, 2), 0x6F), vec![Cell(29, 2)]);
        assert_eq!(stairs_warp_leads_onto(Cell(1, 6), 0x6A), vec![Cell(1, 5), Cell(2, 6), Cell(1, 7), Cell(0, 6)]);
        assert!(stairs_warp_leads_onto(Cell(1, 6), 0x00).is_empty());
        // The west flight with its warp turned to 0x6F (down-left): it goes down.
        let mut other = m.clone();
        let n = other.width() * 2 + 28;
        other.behaviors[n] = 0x6F;
        let p = plan(&other);
        let west = p.pieces.iter().find(|q| q.cells.contains(&Cell(27, 2))).expect("the west flight");
        assert_eq!(west.stairs.map(|(up, _)| up), Some(false));
    }

    #[test]
    fn a_stairs_goes_the_way_its_warp_leads() {
        let w = world();
        let (mut decided, mut undecided, mut bad) = (0usize, Vec::<String>::new(), Vec::<String>::new());
        for m in w.maps.iter().filter(|m| m.indoor) {
            let (d, u, b) = stairs_by_their_warps(m, &plan(m));
            decided += d;
            undecided.extend(u);
            bad.extend(b);
        }
        eprintln!("stairs census: {decided} planned stairs have a FireRed stairs warp (up or down), {} have none, {} disagree", undecided.len(), bad.len());
        // The stairs the census cannot judge, each with its reason (the warps are pokefirered data/maps/<map>/map.json):
        // - CeladonCity_Hotel: the hotel's warps are its three exits to Celadon City ((3,10), (4,9), (5,10)); it has no way to another floor, its staircase is set dressing.
        // (Silph Co.'s one cell of metatile 0x271 between its stair warps on every floor is no stairs: it is the wall under the floor sign, D-1107.)
        let expected: Vec<&str> = vec![
            "CeladonCity_Hotel stairs up at [Cell(0, 2), Cell(1, 2)]: no FireRed stairs warp leads onto it",
        ];
        assert_eq!(undecided, expected, "the stairs the census cannot judge ({decided} have a FireRed stairs warp)");
        assert!(bad.is_empty(), "{bad:#?}");
    }

    /// W10 (the stairs census's two cases): a room of FireRed's whose stairs carry a FireRed stairs-warp behaviour (the first of the named ones
    /// with such a stairs: Red's house, a Celadon department store floor, the Pokemon Tower, Silph Co) is planned the way those behaviours go,
    /// so the census's rule says 0 disagreeing; the same plan with every stairs turned the other way says more than 0.
    #[test]
    fn the_stairs_census_says_zero_for_a_good_room_and_more_for_a_bad_one() {
        let w = world();
        let named = ["PalletTown_PlayersHouse_2F", "PalletTown_PlayersHouse_1F", "CeladonCity_DepartmentStore_2F", "PokemonTower_2F", "SilphCo_2F"];
        let (m, good) = named
            .iter()
            .filter_map(|n| w.maps.iter().find(|m| m.source == *n))
            .map(|m| (m, plan(m)))
            .find(|(m, p)| stairs_by_their_warps(m, p).0 > 0)
            .expect("one of the named rooms plans a stairs with a FireRed stairs-warp behaviour");
        let bad = stairs_by_their_warps(m, &good).2;
        assert!(bad.is_empty(), "a room known good ({}): {bad:?}", m.source);
        let mut turned = good.clone();
        for q in turned.pieces.iter_mut() {
            if let Some((up, side)) = q.stairs {
                q.stairs = Some((!up, side));
            }
        }
        assert!(!stairs_by_their_warps(m, &turned).2.is_empty(), "the same stairs turned the wrong way: the census must disagree");
    }

    /// The warp census's one rule (D-563), for one room: the plan's and the playtest tour's own (`shows_marker`).
    fn shows_a_marker(m: &Map, p: &Plan, steps: &[(Cell, bool)], c: Cell) -> bool {
        shows_marker(m, p, steps, c)
    }

    /// W10 (the warp census's two cases): the census's rule says 0 for a room known good (Red's house, 1F: its warps are on the mat and on the
    /// stairs, and the census above passes on it) and more than 0 for the same room with everything that marks a warp taken out of its plan.
    #[test]
    fn the_warp_census_says_zero_for_a_good_room_and_more_for_a_bad_one() {
        let w = world();
        let m = w.maps.iter().find(|m| m.source == "PalletTown_PlayersHouse_1F").expect("Red's house 1F is in the world");
        let count = |p: &Plan| {
            let steps = stair_steps(m, p);
            m.warps.iter().filter(|x| x.source_index != LANE && !shows_a_marker(m, p, &steps, x.at)).count()
        };
        let good = plan(m);
        assert!(good.complete() && m.warps.iter().any(|x| x.source_index != LANE), "the good case is a complete room with warps");
        assert_eq!(count(&good), 0, "a room known good: every warp shows its marker");
        let mut bad = good.clone();
        (bad.openings, bad.door_cells, bad.door_mats, bad.doors, bad.marked) = Default::default();
        bad.pieces.retain(|q| !STAIRS.contains(&q.kind.as_str()));
        assert!(count(&bad) > 0, "the same room with no door, mat, opening, mark or stairs drawn: the census must find its warps bare ({})", count(&bad));
    }

    /// D-563: every way out of a room (`ways_out`: a warp that fires, D-1106) shows its FireRed marker: it lies on a mat, in a door or an
    /// opening, on a way between floors (the cell beside its stairs), or on a cell the room marks. A census over every room, built or not (D-624), and over the indoor side of every
    /// outdoor door; each list is printed whole and must be empty.
    #[test]
    fn every_warp_of_a_room_shows_its_marker() {
        let w = world();
        let shown = shows_a_marker;
        let mut bad: std::collections::BTreeMap<String, Vec<String>> = std::collections::BTreeMap::new();
        // D-624: the same census over the rooms whose plan is not complete (not built yet, a stand-in) and the indoor side of every outdoor door
        // (the arrival cell of each warp from outside into a room). Report-only in #616; a hard assert since its first counts were 0 and 1 (the
        // robbed house's hole, now shown by the rule).
        let mut unbuilt: std::collections::BTreeMap<String, Vec<String>> = std::collections::BTreeMap::new();
        let (mut looked, mut warps, mut skipped) = (0, 0, 0);
        let mut lifts = 0;
        for m in w.maps.iter().filter(|m| m.indoor && !ways_out(m).is_empty()) {
            let p = plan(m);
            let complete = p.complete();
            if !complete {
                skipped += 1;
            } else {
                looked += 1;
            }
            let steps = stair_steps(m, &p);
            // (a lift's doors are dynamic warps: they lead wherever the lift was called from)
            let to = |c: Cell| m.warps.iter().find(|x| x.at == c && x.source_index != LANE).map_or("the lift's floor".to_string(), |x| x.map.clone());
            lifts += m.dynamic_warps.len();
            // Each entry as the playtest's warp census reads it from this test's output (playtest.ps1 Invoke-WarpCensus: "<map> warp at (x, z)
            // to <map>"), so a gap is filed as a record, not counted as none.
            let mut gaps = Vec::new();
            for c in ways_out(m) {
                if p.dead_warps.contains(&c) {
                    continue;
                }
                if complete {
                    warps += 1;
                }
                if !shown(m, &p, &steps, c) {
                    gaps.push(c);
                    let list = if complete { &mut bad } else { &mut unbuilt };
                    list.entry(m.id.clone()).or_default().push(format!("{} warp at ({}, {}) to {}", m.id, c.0, c.1, to(c)));
                }
            }
            // The playtest's map tour asks the same of a built room (`warps_without_marker`): it finds exactly these, and nothing for a room
            // not built. (Until 12-14 the tour filed the two Cerulean houses while this census said 0.)
            assert_eq!(warps_without_marker(m), complete.then_some(gaps), "{}: the tour's rule and the census's disagree", m.id);
        }
        // The indoor side of every outdoor door: the room a warp from outside leads into must show a marker at (or beside) the arrival cell.
        let mut arrivals = (0usize, 0usize);
        let mut indoor_side: std::collections::BTreeMap<String, Vec<String>> = std::collections::BTreeMap::new();
        for m in w.maps.iter().filter(|m| !m.indoor) {
            for warp in m.warps.iter().filter(|x| x.source_index != LANE) {
                let room = w.map(&warp.map);
                if !room.indoor {
                    continue;
                }
                arrivals.0 += 1;
                let p = plan(room);
                let steps = stair_steps(room, &p);
                let c = warp.to;
                let any = |d: i32| room.warps.iter().any(|x| x.source_index != LANE && (x.at.0 - c.0).abs() + (x.at.1 - c.1).abs() <= d && shown(room, &p, &steps, x.at));
                if any(1) {
                    arrivals.1 += 1;
                } else {
                    indoor_side.entry(room.id.clone()).or_default().push(format!("from {} ({}, {}) arrives at ({}, {})", m.id, warp.at.0, warp.at.1, c.0, c.1));
                }
            }
        }
        let n_unbuilt: usize = unbuilt.values().map(Vec::len).sum();
        let n_side: usize = indoor_side.values().map(Vec::len).sum();
        eprintln!("warp census (D-624): {n_unbuilt} warps with nothing drawn on them in {} rooms whose plan is not complete: {unbuilt:#?}", unbuilt.len());
        eprintln!("warp census (D-624): {} outdoor doors lead into a room; {} show a marker beside their arrival cell, {n_side} do not: {indoor_side:#?}", arrivals.0, arrivals.1);
        let missed: usize = bad.values().map(Vec::len).sum();
        eprintln!("warp census: {warps} warps in {looked} rooms ({skipped} rooms not built yet, counted in the list above), {missed} with nothing drawn on them, in {} rooms", bad.len());
        assert!(looked > 0, "no room was looked at");
        assert_eq!(lifts, 6, "the lifts' doors are looked at too: the six dynamic warps of the four lifts");
        // Each lift's own door, by name: among its ways out, and shown (its exit mat, or the opening in the wall row below it).
        for (lift, doors) in [
            ("silph_co_elevator", vec![Cell(2, 5)]),
            ("celadon_dept_store_elevator", vec![Cell(2, 5), Cell(2, 6)]),
            ("rocket_hideout_elevator", vec![Cell(1, 5), Cell(2, 5)]),
            ("trainer_tower_elevator", vec![Cell(2, 5)]),
        ] {
            let m = w.map(lift);
            let (p, ways) = (plan(m), ways_out(m));
            let steps = stair_steps(m, &p);
            for c in doors {
                assert!(ways.contains(&c) && shown(m, &p, &steps, c), "{lift}: its door {c:?} is a way out with its marker");
            }
        }
        assert!(bad.is_empty(), "{missed} warps with nothing drawn on them (a door, an opening that shows the light outside, a mat or a way between floors is what shows one), by map: {bad:#?}");
        assert!(arrivals.0 > 0, "no outdoor door into a room was looked at");
        assert!(unbuilt.is_empty(), "{n_unbuilt} warps with nothing drawn on them in rooms whose plan is not complete, by map: {unbuilt:#?}");
        assert!(indoor_side.is_empty(), "{n_side} outdoor doors whose room shows no marker at or beside the arrival cell, by room: {indoor_side:#?}");
    }

    /// The burgled house's back wall is broken open (BUG-df379293: it was drawn whole): no framed door at the warp (4, 1), the wall there
    /// low rubble between its standing sides, its cell floor. The BADGE GUY's house next door keeps FireRed's plain back doorway at (3, 1)
    /// (BUG-af14a580: #532 had put the hole there): a door in its frame with its mat inside, the wall behind it whole.
    #[test]
    fn the_burgled_house_has_a_hole_in_its_back_wall_and_the_badge_house_a_door() {
        let w = world();
        let height = |p: &Plan, x: f32| p.walls.iter().filter(|b| b.rect.lo[0] < x && b.rect.hi[0] > x && b.rect.lo[1] < 0.).map(|b| b.height).fold(f32::MIN, f32::max);
        let burgled = w.maps.iter().find(|m| m.source == "CeruleanCity_House2").unwrap();
        let p = plan(burgled);
        assert!(p.doors.iter().all(|d| d.row != vec![Cell(4, 1)]) && !p.door_cells.contains(&Cell(4, 1)), "no door in the hole");
        assert!(!p.door_mats.iter().flatten().any(|c| *c == Cell(4, 2)), "no doormat inside the hole (RC-27)");
        assert!(p.floor.contains(&Cell(4, 1)), "its cell is walked on");
        let (left, middle, right) = (height(&p, 3.), height(&p, 4.), height(&p, 5.));
        assert!(middle < 0.5 && left > 1.4 && right > middle, "rubble in the middle, the wall standing at its sides: {left} {middle} {right}");
        assert_eq!(warps_without_marker(burgled), Some(Vec::new()), "the hole is the way out's marker");
        let badge = w.maps.iter().find(|m| m.source == "CeruleanCity_House1").unwrap();
        let p = plan(badge);
        assert!(!ways_out(badge).iter().any(|c| is_broken_wall(badge, *c)), "no hole in the badge house");
        let door = p.doors.iter().find(|d| d.row == vec![Cell(3, 1)]).expect("the back doorway is a door");
        assert!(door.framed && door.mat == vec![Cell(3, 2)], "a door in FireRed's frame, its mat inside: {door:?}");
        assert_eq!(height(&p, 3.), WALL_HIGH, "the back wall stands whole behind the doorway");
        assert_eq!(warps_without_marker(badge), Some(Vec::new()), "every way out of the badge house shows its marker");
    }

    /// The hole is a hole outside too: the warps at Cerulean's (31, 8) and (31, 9) into the burgled house's back are the broken wall, its
    /// front door (30, 11) is a door, and so are both doors of the BADGE GUY's house, (10, 8) at the back and (10, 11) at the front.
    #[test]
    fn the_back_hole_is_a_hole_outside_and_the_front_is_a_door() {
        let w = world();
        let city = w.maps.iter().find(|m| m.id == "cerulean").unwrap();
        assert!(is_broken_wall_warp(&w, city, Cell(31, 8)) && is_broken_wall_warp(&w, city, Cell(31, 9)) && !is_broken_wall_warp(&w, city, Cell(30, 11)));
        assert!(!is_broken_wall_warp(&w, city, Cell(10, 8)) && !is_broken_wall_warp(&w, city, Cell(10, 11)));
        assert_eq!(w.maps.iter().filter(|m| m.warps.iter().any(|x| is_broken_wall_warp(&w, m, x.at))).count(), 1, "one map has the hole");
    }

    /// The census of the broken wall (it joins rooms.json's `bare` to FireRed's own data, which #532 named by hand in the wrong house): over
    /// every map, the hole cells (`is_broken_wall`) are exactly the warp cells FireRed puts a wall hole's sign on (a bg_event whose script
    /// ends `_WallHole`: CeruleanCity_House2's at (4, 1), "TEAM ROCKET left a way out!"), each a way out of a room drawn with the burgled
    /// house's own tileset (gTileset_BurgledHouse), in FireRed's doorway frame of that tileset: one cell.
    #[test]
    fn the_broken_wall_is_where_firered_draws_it() {
        let w = world();
        let mut holes: Vec<(String, Cell)> = Vec::new();
        let mut signs: Vec<(String, Cell)> = Vec::new();
        for m in &w.maps {
            for c in m.warps.iter().map(|x| x.at).chain(rooms().rooms.iter().filter(|r| r.map == m.source).flat_map(|r| r.bare.iter().copied())) {
                if is_broken_wall(m, c) && !holes.contains(&(m.source.clone(), c)) {
                    holes.push((m.source.clone(), c));
                }
            }
            for s in m.signs.iter().filter(|s| s.script.ends_with("_WallHole") && m.warps.iter().any(|x| x.at == s.at)) {
                signs.push((m.source.clone(), s.at));
            }
        }
        assert_eq!(holes, signs, "the holes rooms.json names are FireRed's wall holes");
        assert_eq!(holes, vec![("CeruleanCity_House2".to_string(), Cell(4, 1))]);
        for (source, c) in &holes {
            let m = w.maps.iter().find(|m| &m.source == source).unwrap();
            assert!(m.indoor && ways_out(m).contains(c), "{source} {c:?}: the hole is a way out of a room");
            assert_eq!(m.tilesets.get(1).map(String::as_str), Some("secondary/burgled_house"), "{source}: drawn with the burgled house's tileset");
            for x in [c.0 - 1, c.0, c.0 + 1] {
                assert_eq!(metatile(m, Cell(x, c.1)).0, "secondary/burgled_house", "{source} ({x}, {}): the hole's frame is the tileset's own", c.1);
                assert_eq!(cell_kind(m, Cell(x, c.1)), CellKind::Kind("doorway".into()), "{source} ({x}, {}): FireRed's doorway frame", c.1);
            }
        }
    }

    /// The owner's find (12-07, the S.S. ANNE's 2F corridor: "blue walks out of the wall and doesn't come down the stairs"): a person who stands
    /// on a warp cell (a scripted walk starts there: the rival out of the Captain's door, a guard out of the stairs) stands where the room draws
    /// a way through: a stairs piece's cell or a door's cell. Every FireRed object and every own person of every built room is checked; the
    /// ones that do not are listed and named here with the reason, so a new one fails.
    #[test]
    fn a_person_who_starts_on_a_warp_starts_on_the_drawn_stairs_or_door() {
        let w = world();
        let actors = crate::actors::Data::source();
        let mut starts: Vec<(String, String, Cell)> = vec![];
        for m in built_maps(&w) {
            if let Some(a) = actors.maps.get(&m.id) {
                for o in &a.objects {
                    starts.push((m.id.clone(), format!("FireRed object {} ({})", o.local_id, o.graphics), o.at));
                }
            }
            for p in crate::own_scenes::file().people.iter().filter(|p| p.map == m.id) {
                starts.push((m.id.clone(), format!("own person {}", p.id), p.at));
            }
        }
        let mut faults = vec![];
        for (id, who, at) in starts {
            let m = w.maps.iter().find(|m| m.id == id).unwrap();
            if !m.warps.iter().any(|x| x.at == at) {
                continue;
            }
            let p = plan(m);
            let drawn = stair_steps(m, &p).iter().any(|(c, _)| *c == at)
                || p.pieces.iter().any(|q| (q.kind.contains("stairs") || q.kind.contains("door")) && q.cells.contains(&at))
                || p.doors.iter().any(|d| d.row.contains(&at));
            // (an opening in the wall or a doormat alone is a hole: the person walks out of the wall, the owner's find)
            if !drawn {
                faults.push(format!("{id} {at:?}: {who} starts on a warp where no stairs or door is drawn"));
            }
        }
        assert!(faults.is_empty() || faults.iter().all(|f| KNOWN_WARP_STARTS.iter().any(|k| f.starts_with(k))), "{faults:#?}");
        println!("warp starts without a drawn way: {faults:#?}");
    }

    /// People that start on a warp cell where the room draws no stairs or door, named with why (none yet: the first run lists them).
    // Two Island's Game Corner: the biker stands on the cell of the exit warp, a floor cell the room marks with a doormat (D-563), not a door
    // in a wall: he does not walk out of a wall, so nothing is missing (the owner's find was a person coming out of a wall or stairs).
    const KNOWN_WARP_STARTS: [&str; 1] = ["two_island_game_corner Cell(5, 8): FireRed object 2 (OBJ_EVENT_GFX_BIKER)"];

    /// rooms-sevii-by-rule (the Trainer Tower's stills showed the player arriving inside the stairs up): a stairs with a directional stair warp
    /// beside its steps is stepped on from the side FireRed takes the warp from (the LEFT warps walking west, so from the east; the RIGHT ones
    /// from the west: field_control_avatar.c 924-942), and its box covers no cell one walks on, in every indoor map (its cells that are no
    /// step are wall: `every_blocked_cell_is_at_least_half_covered` holds them). The stairs this rule moved, each exactly.
    #[test]
    fn stairs_with_a_side_warp_face_the_way_firered_takes_it_and_cover_no_walked_cell() {
        let w = world();
        let mut wrong: Vec<String> = Vec::new();
        for m in w.maps.iter().filter(|m| m.indoor) {
            let p = plan(m);
            let open = |c: Cell| m.in_bounds(c) && m.tiles[c.1 as usize].as_bytes()[c.0 as usize] != b'X';
            for warp in m.warps.iter().filter(|x| x.source_index != LANE) {
                let entry = match m.behavior(warp.at) {
                    0x6D | 0x6F => Side::East,
                    0x6C | 0x6E => Side::West,
                    _ => continue,
                };
                let step = if entry == Side::East { -1 } else { 1 };
                for q in p.pieces.iter().filter(|q| q.stairs.is_some() && q.cells.contains(&Cell(warp.at.0 + step, warp.at.1))) {
                    let (_, got) = q.stairs.unwrap();
                    if got != entry {
                        wrong.push(format!("{} {} {:?}: stepped on from {} where FireRed takes its warp {:?} from {}", m.source, q.kind, q.cells, got.name(), warp.at, entry.name()));
                    }
                    let (lo, hi) = ((q.rect.lo[0] + 0.5).round() as i32, (q.rect.hi[0] - 0.5).round() as i32);
                    let (lz, hz) = ((q.rect.lo[1] + 0.5).round() as i32, (q.rect.hi[1] - 0.5).round() as i32);
                    for c in (lz..=hz).flat_map(|z| (lo..=hi).map(move |x| Cell(x, z))).filter(|&c| open(c)) {
                        wrong.push(format!("{} {} {:?}: its box covers {:?}, a cell one walks on", m.source, q.kind, q.cells, c));
                    }
                }
            }
        }
        assert!(wrong.is_empty(), "{wrong:#?}");
        let cells = |v: &[(i32, i32)]| v.iter().map(|&(x, z)| Cell(x, z)).collect::<Vec<_>>();
        let moved: [(&str, &str, Vec<Cell>, Side); 13] = [
            ("TrainerTower_1F", "stairs up", cells(&[(13, 5), (14, 5), (13, 6), (14, 6), (13, 7), (14, 7)]), Side::East),
            ("TrainerTower_1F", "stairs down", cells(&[(2, 5), (3, 5), (2, 6), (3, 6), (2, 7), (3, 7)]), Side::East),
            ("CeladonCity_GameCorner", "stairs down", cells(&[(16, 2), (17, 2), (16, 3), (17, 3), (16, 4), (17, 4)]), Side::West),
            ("PokemonMansion_1F", "stairs up", cells(&[(11, 12), (12, 12), (11, 13), (12, 13), (11, 14), (12, 14)]), Side::West),
            ("PokemonMansion_2F", "stairs up", cells(&[(10, 2), (11, 2), (10, 3), (11, 3), (10, 4), (11, 4)]), Side::West),
            ("PokemonMansion_2F", "stairs up", cells(&[(10, 13), (11, 13), (10, 14), (11, 14), (10, 15), (11, 15)]), Side::West),
            ("PokemonMansion_2F", "stairs up", cells(&[(35, 21), (36, 21), (35, 22), (36, 22), (35, 23), (36, 23)]), Side::West),
            ("PokemonMansion_B1F", "stairs up", cells(&[(35, 28), (36, 28), (35, 29), (36, 29), (35, 30), (36, 30)]), Side::West),
            ("SSAnne_1F_Corridor", "stairs up", cells(&[(1, 7), (1, 8), (2, 8), (1, 9), (2, 9)]), Side::East),
            ("RocketHideout_B3F", "stairs down", cells(&[(13, 17), (14, 17), (13, 18), (14, 18), (13, 19), (14, 19)]), Side::East),
            ("PokemonTower_1F", "stairs up", cells(&[(19, 8), (20, 8), (19, 9), (20, 9), (19, 10), (20, 10)]), Side::West),
            ("CeladonCity_Condominiums_Roof", "stairs down", cells(&[(5, 2), (6, 2), (5, 3), (6, 3)]), Side::West),
            ("CeladonCity_Condominiums_Roof", "stairs down", cells(&[(11, 2), (12, 2), (11, 3), (12, 3)]), Side::West),
        ];
        for (source, kind, want, side) in moved {
            let m = w.maps.iter().find(|m| m.source == source).unwrap();
            let p = plan(m);
            let q = p.pieces.iter().find(|q| q.kind == kind && q.cells == want).unwrap_or_else(|| panic!("{source}: no {kind} on {want:?}"));
            assert_eq!(q.stairs.unwrap().1, side, "{source} {kind} {want:?}");
        }
    }

    /// rooms-fuchsia-gym-invisible-walls: Koga's maze (FuchsiaCity_Gym, metatiles 282 and 28a, the kind "invisible wall") blocks every step
    /// onto it and the room draws nothing there but its floor, as FireRed draws it: the plan's unseen cells are exactly the maze's 54, each
    /// blocked, each floor, under no piece and no wall box.
    #[test]
    fn the_fuchsia_gym_s_maze_blocks_and_draws_nothing_but_floor() {
        let w = world();
        let m = w.maps.iter().find(|m| m.source == "FuchsiaCity_Gym").unwrap();
        assert!(built(m), "the Fuchsia Gym is built");
        let p = plan(m);
        let maze: Vec<Cell> = (0..m.height() as i32).flat_map(|z| (0..m.width() as i32).map(move |x| Cell(x, z))).filter(|&c| matches!(metatile(m, c).1, 0x282 | 0x28a)).collect();
        assert_eq!(maze.len(), 54);
        let mut unseen = p.unseen.clone();
        unseen.sort_by_key(|c| (c.1, c.0));
        assert_eq!(unseen, maze);
        for &c in &maze {
            assert!(!m.terrain_walkable(c), "{c:?} blocks the step");
            assert!(p.floor.contains(&c), "{c:?}: the floor is drawn");
            assert!(!p.pieces.iter().any(|q| q.cells.contains(&c)), "{c:?}: no piece stands there");
            assert!(!p.walls.iter().any(|b| b.rect.covers(c) > 0.), "{c:?}: no wall stands there");
        }
    }

    /// S.S. ANNE 2F (RELEASE-LIST: the rival walks out of the wall instead of coming down the drawn stairs): the rival's scripted walks
    /// (FireRed's RivalApproach and RivalExit movements, read from the imported script bytes) start on the cell he stands on and every cell he
    /// steps on is a cell one walks on or a stairs cell, so he comes out of the way the room draws and never through a wall.
    #[test]
    fn the_rival_on_the_s_s_anne_2f_corridor_walks_only_on_floor_or_stairs() {
        let w = world();
        let m = w.maps.iter().find(|m| m.id == "ssanne_2f_corridor").unwrap();
        let field = crate::field::Data::source();
        let actors = crate::actors::Data::source();
        let start = actors.maps.get("ssanne_2f_corridor").and_then(|a| a.objects.iter().find(|o| o.graphics.contains("BLUE"))).map(|o| o.at).expect("the rival stands on the corridor");
        let moves = |label: &str| -> Vec<u8> {
            let mut i = field.labels[&format!("SSAnne_2F_Corridor_Movement_{label}")] as usize;
            let mut out = vec![];
            while field.bytes[i] != 0xFE {
                out.push(field.bytes[i]);
                i += 1;
            }
            out
        };
        let step = |c: Cell, a: u8| match a {
            0x10 => Cell(c.0, c.1 + 1),
            0x11 => Cell(c.0, c.1 - 1),
            0x12 => Cell(c.0 - 1, c.1),
            0x13 => Cell(c.0 + 1, c.1),
            _ => c,
        };
        let p = plan(m);
        let stairs: Vec<Cell> = p.pieces.iter().filter(|q| q.kind.contains("stairs")).flat_map(|q| q.cells.clone()).collect();
        let mut bad = vec![];
        for side in ["Left", "Mid", "Right"] {
            let mut c = start;
            let mut path = vec![c];
            for a in moves(&format!("RivalApproach{side}")) {
                c = step(c, a);
                path.push(c);
            }
            for a in moves(&format!("RivalExit{side}")) {
                c = step(c, a);
                path.push(c);
            }
            for c in &path {
                if !(m.walkable(*c) || stairs.contains(c)) {
                    bad.push(format!("{side}: {c:?}"));
                }
            }
        }
        assert!(bad.is_empty(), "the rival steps where nothing is walkable or a stairs: {bad:?} (start {start:?}, stairs {stairs:?})");
    }
}

#[cfg(test)]
mod rail_tests {
    use super::*;
    use crate::{cell_kinds::*, stair_lanes::*, open_sky::*, floor_geom::{Rect, Side}};

    /// link-rooms-honest-upstairs: every Pokemon Center's upstairs (19) is a built room whose ways all lead to a map of the world, and whose
    /// two link-room doors (the warps tools/import_world.py deleted by name, world-report.json `deleted_link_warps`: the Union Room's and the
    /// Trade Center's, cells (5, 1) and (9, 1)) are drawn shut: FireRed's blocked doorway is the wall it stands in (no opening, no door, no mat,
    /// no marker), and no mat on the floor stands at or beside one. Every warp of the floor shows its marker (D-563).
    #[test]
    fn every_center_upstairs_draws_its_link_doors_shut_and_leads_nowhere_missing() {
        let w = crate::World::load(&crate::game_data("world.json")).unwrap();
        let report: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(crate::game_data("world-report.json")).unwrap()).unwrap();
        let deleted: Vec<(String, Cell)> = report["deleted_link_warps"]
            .as_array()
            .unwrap()
            .iter()
            .map(|d| (d["map"].as_str().unwrap().to_string(), Cell(d["at"][0].as_i64().unwrap() as i32, d["at"][1].as_i64().unwrap() as i32)))
            .collect();
        let ups: Vec<&Map> = w.maps.iter().filter(|m| m.source.ends_with("_PokemonCenter_2F")).collect();
        assert_eq!(ups.len(), 19);
        let mut shut = 0;
        for m in ups {
            assert!(built(m), "{} is a built room", m.source);
            // The three Cable Club attendants stand on every floor (event_scripts.s 1235-1245); what each says with no partner and no
            // adapter is FireRed's own line (field_screen's the_center_attendants_answer_as_firered_does_with_no_partner_and_no_adapter).
            let mut attendants: Vec<&str> = m.npcs.iter().map(|n| n.script.as_str()).filter(|s| s.ends_with("Attendant") && s.starts_with("Common_EventScript_")).collect();
            attendants.sort();
            assert_eq!(
                attendants,
                ["Common_EventScript_DirectCornerAttendant", "Common_EventScript_UnionRoomAttendant", "Common_EventScript_WirelessClubAttendant"],
                "{}",
                m.source
            );
            for warp in &m.warps {
                assert!(w.maps.iter().any(|n| n.id == warp.map), "{} {:?} leads to {}, which the world does not hold", m.source, warp.at, warp.map);
            }
            assert_eq!(warps_without_marker(m), Some(Vec::new()), "{}", m.source);
            let doors: Vec<Cell> = deleted.iter().filter(|(id, _)| *id == m.id).map(|(_, c)| *c).collect();
            assert_eq!(doors, vec![Cell(5, 1), Cell(9, 1)], "{}: the Union Room's and the Trade Center's doors", m.source);
            let p = plan(m);
            let mats = crate::mats(m);
            for c in doors {
                assert!(!m.shipped_walkable(c), "{} {c:?}: FireRed blocks the doorway", m.source);
                assert!(p.walls.iter().any(|b| b.rect == Rect::of_cell(c)), "{} {c:?}: drawn as the wall it stands in", m.source);
                let near = |o: &Cell| (o.0 - c.0).abs() + (o.1 - c.1).abs() <= 1;
                assert!(
                    !p.openings.iter().any(near)
                        && !p.door_cells.contains(&c)
                        && !p.doors.iter().any(|d| d.row.iter().any(near) || d.mat.iter().any(near))
                        && !p.door_mats.iter().flatten().any(near)
                        && !p.marked.iter().any(near)
                        && !mats.iter().any(|x| x.cells.iter().any(near)),
                    "{} {c:?}: nothing drawn there or beside it says it is a way",
                    m.source
                );
                shut += 1;
            }
        }
        assert_eq!(shut, 38);
    }
}


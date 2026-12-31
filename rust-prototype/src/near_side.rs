//! A room's open side follows the eye (BUG-5e1a7c5d, D-2187, design/fourth-wall-design-1230.md): a room or cave is a box open to the
//! south in the files, and for a turned camera the side toward it opens instead. One table a place, made from its cells and `solid`
//! heights: what stands in a rim cell higher than LOW over the floor it faces is not drawn for an eye beyond all the cell's lines.
//! Nothing thins, nothing is see-through and nothing follows RED: a side is there or it is not. Cells run x to x + 1 in here (the
//! files' frame); the game's cells are half a cell west and north of that (`world_zone::CELL_SHIFT`).

use crate::Cell;
use std::collections::HashMap;

/// false: today's rooms whole (the fourth wall never drawn, nothing gives way). His word undoes the rule in this one line.
pub const WALLS_GIVE_WAY: bool = true;
/// Nothing this low ever gives way (made_rooms.COUNTER).
const COUNTER: f32 = 0.74;
/// Floors, mats and steps lie under this over the floor they face and are never touched.
pub const LOW: f32 = 0.25;
/// The buffer the shader reads is this many cells a side, a ring of one cell round the grid with it.
pub const SIDE: usize = 128;
/// The table's words ahead of its cells: the grid's width, its rows, whether the rule is on (0 out of doors), one spare.
pub const HEAD: usize = 4;
/// The name's ending by which the game knows the fourth wall (the maker's: FORM.md).
pub const FOURTH: &str = "_fourthwall";

/// One line of a cell: axis 0 = x, 1 = z; side -1: the eye's coordinate under `edge`, +1: over it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Line {
    pub axis: usize,
    pub side: i32,
    pub edge: i32,
}

/// A place's table. Empty (`Table::default`) out of doors.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Table {
    pub wide: i32,
    pub rows: i32,
    pub lines: HashMap<(i32, i32), Vec<Line>>,
    /// The floor each cell with lines faces.
    pub floor: HashMap<(i32, i32), f32>,
}

/// The way from a cell on a side of the room to what it faces: N, S, W, E.
const WAYS: [(i32, i32); 4] = [(0, 1), (0, -1), (1, 0), (-1, 0)];
const SOUTH: usize = 1;

/// 'F' walked, 'W' wall and all outside, 'L' low (a counter, a step, a sill), 'T' a thing (a shelf, a TV).
struct Classes {
    of: HashMap<(i32, i32), u8>,
    order: Vec<(i32, i32)>,
}

impl Classes {
    fn get(&self, at: (i32, i32)) -> Option<u8> {
        self.of.get(&at).copied()
    }

    /// Whether a neighbour of `at` across the run (dx, dz) is one of `stop`: it bounds something itself and ends the run.
    fn beside(&self, at: (i32, i32), (dx, dz): (i32, i32), stop: &[u8]) -> bool {
        [(at.0 + dz, at.1 + dx), (at.0 - dz, at.1 - dx)].into_iter().any(|c| self.get(c).is_some_and(|k| stop.contains(&k)))
    }

    /// The cells to the first `stop` cell straight along `way`; None where there is none.
    fn run(&self, mut at: (i32, i32), way: (i32, i32), through: u8, stop: &[u8]) -> Option<i32> {
        let mut n = 0;
        loop {
            at = (at.0 + way.0, at.1 + way.1);
            n += 1;
            let k = self.get(at)?;
            if stop.contains(&k) {
                return Some(n);
            }
            if k != through || self.beside(at, way, stop) {
                return None;
            }
        }
    }
}

/// The floor a cell faces: the nearest walked cell's (the first of equals, north to south, west to east).
fn faced(walked: &[((i32, i32), f32)], at: (i32, i32)) -> f32 {
    walked.iter().min_by_key(|(c, _)| (c.0 - at.0).pow(2) + (c.1 - at.1).pow(2)).map_or(0., |w| w.1)
}

/// The table of a place `wide` by `rows`: `floor` gives a walked cell's height and None for the rest, `tops` the `solid` heights,
/// `rest` how far behind RED on the ground the resting eye stands when he is on that cell.
pub fn table(wide: i32, rows: i32, floor: impl Fn(i32, i32) -> Option<f32>, tops: &HashMap<Cell, f32>, rest: impl Fn(i32, i32) -> f32) -> Table {
    let walked: Vec<((i32, i32), f32)> =
        (0..rows).flat_map(|z| (0..wide).map(move |x| (x, z))).filter_map(|(x, z)| floor(x, z).map(|h| ((x, z), h))).collect();
    let over = |at: (i32, i32)| tops.get(&Cell(at.0, at.1)).map(|top| top - faced(&walked, at));
    let inside = |(x, z): (i32, i32)| x >= 0 && z >= 0 && x < wide && z < rows;
    // the room's wall height: the commonest of the tall shut cells', the first met of equals
    let mut tall: Vec<(i32, usize)> = Vec::new();
    for z in 0..rows {
        for x in 0..wide {
            if floor(x, z).is_none() {
                if let Some(h) = over((x, z)).filter(|h| *h > 1.) {
                    let tenth = (h * 10.).round() as i32;
                    match tall.iter_mut().find(|t| t.0 == tenth) {
                        Some(t) => t.1 += 1,
                        None => tall.push((tenth, 1)),
                    }
                }
            }
        }
    }
    let most = tall.iter().map(|t| t.1).max().unwrap_or(0);
    let wall = tall.iter().find(|t| t.1 == most).map_or(3., |t| t.0 as f32 / 10.);
    let mut k = Classes { of: HashMap::new(), order: Vec::new() };
    for z in -1..=rows {
        for x in -1..=wide {
            let at = (x, z);
            let kind = if inside(at) && floor(x, z).is_some() {
                b'F'
            } else {
                match over(at).filter(|_| inside(at)) {
                    None => b'W',
                    Some(h) if h <= COUNTER => b'L',
                    Some(h) if h >= wall - 0.5 => b'W',
                    Some(_) => b'T',
                }
            };
            k.of.insert(at, kind);
            k.order.push(at);
        }
    }
    let floor_north = |(x, mut z): (i32, i32)| loop {
        z -= 1;
        match k.get((x, z)) {
            None => return false,
            Some(b'F') => return true,
            Some(_) => {}
        }
    };
    let line = |side: usize, (x, z): (i32, i32), n: i32| match side {
        0 => Line { axis: 1, side: -1, edge: z + n },
        2 => Line { axis: 0, side: -1, edge: x + n },
        _ => Line { axis: 0, side: 1, edge: x - n + 1 },
    };
    let mut out: HashMap<(i32, i32), Vec<Line>> = HashMap::new();
    for &at in &k.order {
        let kind = k.of[&at];
        if kind == b'F' || kind == b'L' {
            continue;
        }
        let (through, stop): (u8, &[u8]) = if kind == b'W' { (b'W', b"FLT") } else { (b'T', b"FL") };
        let f: [Option<i32>; 4] = std::array::from_fn(|side| k.run(at, WAYS[side], through, stop));
        if f[SOUTH].is_some() || floor_north(at) || (f[2].is_some() && f[3].is_some()) {
            continue; // it stands south of walked floor (the resting view's own side), or across the room: always drawn
        }
        let lines: Vec<Line> = if kind == b'W' {
            let mut lines: Vec<Line> = (0..4).filter_map(|side| f[side].map(|n| line(side, at, n))).collect();
            if lines.is_empty() {
                // a corner outside: the two edges of the nearest cell that is not wall
                let away = |c: &(i32, i32)| (c.0 - at.0).pow(2) + (c.1 - at.1).pow(2);
                if let Some(&(gx, gz)) = k.order.iter().filter(|c| k.of[*c] != b'W').min_by_key(|c| away(c)) {
                    if at.1 <= gz {
                        if gx != at.0 {
                            lines.push(if at.0 < gx { Line { axis: 0, side: -1, edge: gx } } else { Line { axis: 0, side: 1, edge: gx + 1 } });
                        }
                        if gz != at.1 {
                            lines.push(Line { axis: 1, side: -1, edge: gz });
                        }
                    }
                }
            }
            lines
        } else {
            // a thing gives way only with the wall it leans on
            (0..4).filter(|&side| f[side].is_some() && k.run(at, (-WAYS[side].0, -WAYS[side].1), b'T', b"W").is_some())
                .filter_map(|side| f[side].map(|n| line(side, at, n)))
                .collect()
        };
        if !lines.is_empty() {
            out.insert(at, lines);
        }
    }
    // THE RESTING CHECK: a cell some resting eye would be beyond, with the cell in front of the camera, keeps no lines
    out.retain(|&c, lines| {
        !walked.iter().any(|&((fx, fz), _)| {
            let rest = rest(fx, fz);
            let (mut x0, mut x1) = (fx as f32, fx as f32 + 1.);
            let (z0, mut z1) = (fz as f32 + rest, fz as f32 + 1. + rest); // where the resting eye is while RED is on this cell
            for l in lines.iter() {
                if l.axis == 0 {
                    if l.side < 0 {
                        x1 = x1.min(l.edge as f32);
                    } else {
                        x0 = x0.max(l.edge as f32);
                    }
                } else {
                    z1 = z1.min(l.edge as f32);
                }
            }
            x0 < x1 && z0.max(c.1 as f32) < z1
        })
    });
    let floor = out.keys().map(|&c| (c, faced(&walked, c))).collect();
    Table { wide, rows, lines: out, floor }
}

/// Whether a point of a face (the game's frame, `normal` its own) is drawn for `eye`; `fourth`: a point of the fourth wall.
pub fn drawn(table: &Table, eye: [f32; 3], point: [f32; 3], normal: [f32; 3], fourth: bool) -> bool {
    drawn_as(WALLS_GIVE_WAY, table, eye, point, normal, fourth)
}

/// `drawn` with the switch as given.
pub fn drawn_as(on: bool, table: &Table, eye: [f32; 3], point: [f32; 3], normal: [f32; 3], fourth: bool) -> bool {
    if !on {
        return !fourth;
    }
    if table.wide == 0 {
        return !fourth; // out of doors: no table
    }
    // (the fourth wall's own rule: whatever of it is drawn lies behind a camera that looks north)
    if fourth && eye[2] > point[2] {
        return false;
    }
    // a point's cell is read a hundredth of a cell behind its face; further out than the ring it takes the ring cell nearest it
    let cell = |k: usize| (point[k] - normal[k] * 0.01 + 0.5).floor() as i32;
    let c = (cell(0).clamp(-1, table.wide), cell(2).clamp(-1, table.rows));
    let Some(lines) = table.lines.get(&c) else { return true };
    if point[1] - table.floor.get(&c).copied().unwrap_or(0.) <= LOW {
        return true;
    }
    !lines.iter().all(|l| {
        let at = eye[if l.axis == 0 { 0 } else { 2 }] + 0.5;
        if l.side < 0 { at < l.edge as f32 } else { at > l.edge as f32 }
    })
}

/// The table as the shader reads it: HEAD words, then one u32 a cell of SIDE by SIDE, cell (x, z) at (x + 1) + (z + 1) * SIDE: bits
/// 0-1 the x line (1 under, 2 over), 2-9 its edge + 2, bit 10 a z line, 11-18 its edge + 2, 19-26 the faced floor in sixteenths + 64.
pub fn packed(table: &Table) -> Vec<u32> {
    let mut out = vec![0u32; HEAD + SIDE * SIDE];
    out[0] = table.wide.max(0) as u32;
    out[1] = table.rows.max(0) as u32;
    out[2] = u32::from(WALLS_GIVE_WAY && table.wide > 0);
    let edge = |e: i32| (e + 2).clamp(0, 255) as u32;
    for (&(x, z), lines) in &table.lines {
        let at = |v: i32| usize::try_from(v + 1).ok().filter(|v| *v < SIDE);
        let (Some(i), Some(j)) = (at(x), at(z)) else { continue };
        let mut word = 0;
        for l in lines {
            word |= match l.axis {
                0 => (if l.side < 0 { 1 } else { 2 }) | edge(l.edge) << 2,
                _ => 1 << 10 | edge(l.edge) << 11,
            };
        }
        let floor = table.floor.get(&(x, z)).copied().unwrap_or(0.);
        word |= (((floor * 16.).round() as i32 + 64).clamp(0, 255) as u32) << 19;
        out[HEAD + i + j * SIDE] = word;
    }
    out
}

#[cfg(test)]
#[path = "near_side_tests.rs"]
mod tests;

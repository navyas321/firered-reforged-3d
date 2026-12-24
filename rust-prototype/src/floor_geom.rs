//! A side of a cell and a rectangle of the floor, in cell units: what a thing on the floor is told by.
use crate::Cell;
use std::collections::HashSet;

/// The direction a piece's front looks (toward the cell it is used from, FA-7).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    South,
    East,
    North,
    West,
}

impl Side {
    /// Turn about the vertical axis from a piece made facing south (+z), in radians.
    pub fn yaw(self) -> f32 {
        match self {
            Side::South => 0.,
            Side::East => std::f32::consts::FRAC_PI_2,
            Side::North => std::f32::consts::PI,
            Side::West => -std::f32::consts::FRAC_PI_2,
        }
    }
    pub fn step(self) -> Cell {
        match self {
            Side::South => Cell(0, 1),
            Side::East => Cell(1, 0),
            Side::North => Cell(0, -1),
            Side::West => Cell(-1, 0),
        }
    }
}

/// A rectangle on the floor plan, in cell units (a cell's centre is its number; it spans half a cell each way).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rect {
    pub lo: [f32; 2],
    pub hi: [f32; 2],
}

impl Rect {
    pub fn of_cell(c: Cell) -> Self {
        Rect { lo: [c.0 as f32 - 0.5, c.1 as f32 - 0.5], hi: [c.0 as f32 + 0.5, c.1 as f32 + 0.5] }
    }
    /// The share of cell `c` this rectangle covers (0 to 1).
    pub fn covers(&self, c: Cell) -> f32 {
        let cell = Rect::of_cell(c);
        let w = (self.hi[0].min(cell.hi[0]) - self.lo[0].max(cell.lo[0])).max(0.);
        let d = (self.hi[1].min(cell.hi[1]) - self.lo[1].max(cell.lo[1])).max(0.);
        w * d
    }
    pub fn size(&self) -> [f32; 2] {
        [self.hi[0] - self.lo[0], self.hi[1] - self.lo[1]]
    }
    pub fn centre(&self) -> [f32; 2] {
        [(self.lo[0] + self.hi[0]) / 2., (self.lo[1] + self.hi[1]) / 2.]
    }
}

/// silph-fountains (BUG-2969836b): how wide a fountain pool's rim is, in cells.
pub const POOL_RIM: f32 = 0.2;

/// One rim round the whole pool: a strip `POOL_RIM` wide inside every side of a pool cell that has no pool cell beyond it, and a square in
/// the corner of a cell whose two neighbours are pool and whose diagonal is not (the inner corner of a step). Cells side by side have
/// nothing between them, and no two rects overlap.
pub fn basin_rim(cells: &[Cell]) -> Vec<Rect> {
    let set: HashSet<Cell> = cells.iter().copied().collect();
    let mut out = Vec::new();
    for &c in cells {
        let r = Rect::of_cell(c);
        let open = |x: i32, z: i32| !set.contains(&c.offset(Cell(x, z)));
        let (north, south) = (open(0, -1), open(0, 1));
        if north {
            out.push(Rect { lo: r.lo, hi: [r.hi[0], r.lo[1] + POOL_RIM] });
        }
        if south {
            out.push(Rect { lo: [r.lo[0], r.hi[1] - POOL_RIM], hi: r.hi });
        }
        // The sides along z end where the strips along x begin, so no two rects overlap.
        let z0 = if north { r.lo[1] + POOL_RIM } else { r.lo[1] };
        let z1 = if south { r.hi[1] - POOL_RIM } else { r.hi[1] };
        for (x, x0, x1) in [(-1, r.lo[0], r.lo[0] + POOL_RIM), (1, r.hi[0] - POOL_RIM, r.hi[0])] {
            if open(x, 0) {
                out.push(Rect { lo: [x0, z0], hi: [x1, z1] });
            }
            for z in [-1, 1] {
                if !open(x, 0) && !open(0, z) && open(x, z) {
                    let (y0, y1) = if z < 0 { (r.lo[1], r.lo[1] + POOL_RIM) } else { (r.hi[1] - POOL_RIM, r.hi[1]) };
                    out.push(Rect { lo: [x0, y0], hi: [x1, y1] });
                }
            }
        }
    }
    out
}

/// room-low-blocks (a): a stairs' first steps as one block to a run: the cells that touch along a row are one rectangle, as wide as the run, no gap.
pub fn step_runs(cells: &[Cell]) -> Vec<Rect> {
    let mut sorted: Vec<Cell> = cells.to_vec();
    sorted.sort_by_key(|c| (c.1, c.0));
    sorted.dedup();
    let mut out: Vec<Rect> = Vec::new();
    let mut i = 0;
    while i < sorted.len() {
        let mut j = i;
        while j + 1 < sorted.len() && sorted[j + 1].1 == sorted[i].1 && sorted[j + 1].0 == sorted[j].0 + 1 {
            j += 1;
        }
        let (a, b) = (sorted[i], sorted[j]);
        out.push(Rect { lo: [a.0 as f32 - 0.5, a.1 as f32 - 0.5], hi: [b.0 as f32 + 0.5, b.1 as f32 + 0.5] });
        i = j + 1;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_rectangle_of_a_cell_covers_it_whole_and_its_neighbour_not_at_all() {
        let cell = Rect::of_cell(Cell(3, 4));
        assert_eq!((cell.size(), cell.centre()), ([1., 1.], [3., 4.]));
        assert_eq!((cell.covers(Cell(3, 4)), cell.covers(Cell(4, 4))), (1., 0.));
        assert_eq!(Side::East.step(), Cell(1, 0));
    }
}

//! A side of a cell and a rectangle of the floor, in cell units: what a thing on the floor is told by.
use crate::Cell;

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

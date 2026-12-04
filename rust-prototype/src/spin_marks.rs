//! The spinner floor's marks (R-5): FireRed paints an arrow on each spin tile (behaviours 0x54 right, 0x55 left, 0x56 up,
//! 0x57 down) and a stop pad on each stop tile (0x58), so the player can read the maze. The stand-in rooms draw every cell of an
//! indoor map with one floor picture (tools/import_art.py flattens only the most common plain metatile onto them), so these marks are
//! laid on the cells: our own flat arrow and stop pad, from the cell's behaviour. A new importer picture of FireRed's own tiles would
//! change the art provenance, so it is not used. Pure data and shapes, no drawing: the game draws them (presentation.rs).
use crate::{spin_direction, Cell, Map};

/// The behaviour of a stop tile (MB_STOP_SPINNING).
pub const STOP: u16 = 0x58;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mark {
    /// A spin tile: the arrow points the way it carries RED.
    Arrow(Cell),
    /// A stop tile.
    Stop,
}

/// Every cell of the map that is a spin or stop tile, with its mark.
pub fn marks(map: &Map) -> Vec<(Cell, Mark)> {
    let w = map.width();
    map.behaviors
        .iter()
        .enumerate()
        .filter_map(|(i, &b)| {
            let mark = if b == STOP { Mark::Stop } else { Mark::Arrow(spin_direction(b)?) };
            Some((Cell((i % w) as i32, (i / w) as i32), mark))
        })
        .collect()
}

/// A point `along` the arrow's way and `across` it, in the cell's own plane (x east, z south, the cell's centre the origin).
fn at(d: Cell, along: f32, across: f32) -> [f32; 2] {
    let (fx, fz) = (d.0 as f32, d.1 as f32);
    [fx * along - fz * across, fz * along + fx * across]
}

/// The arrow's shaft: a rectangle, as four corners.
pub fn shaft(d: Cell) -> [[f32; 2]; 4] {
    [at(d, -0.32, -0.09), at(d, 0.06, -0.09), at(d, 0.06, 0.09), at(d, -0.32, 0.09)]
}

/// The arrow's head: a triangle, its tip last.
pub fn head(d: Cell) -> [[f32; 2]; 3] {
    [at(d, 0.04, -0.27), at(d, 0.04, 0.27), at(d, 0.38, 0.)]
}

/// The stop pad's inner square, as four corners.
pub fn pad() -> [[f32; 2]; 4] {
    [[-0.26, -0.26], [0.26, -0.26], [0.26, 0.26], [-0.26, 0.26]]
}

/// The dark square every mark lies on, as four corners.
pub fn backing() -> [[f32; 2]; 4] {
    [[-0.44, -0.44], [0.44, -0.44], [0.44, 0.44], [-0.44, 0.44]]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{World, EAST, NORTH, SOUTH, WEST};

    /// Every spinner and stop cell of the Hideout's floors and the Viridian Gym that the data holds has a mark, pointing the way
    /// the tile carries RED (its behaviour: 0x54 east, 0x55 west, 0x56 north, 0x57 south), and nothing else is marked.
    #[test]
    fn every_spin_and_stop_cell_has_its_mark_pointing_the_right_way() {
        let world = World::load(std::path::Path::new("data/world.json")).expect("the world");
        let mut cells = 0;
        for id in ["rocket_hideout_b1f", "rocket_hideout_b2f", "rocket_hideout_b3f", "rocket_hideout_b4f", "viridian_gym"] {
            let map = world.map(id);
            let marked = marks(map);
            let mut want = 0;
            for (i, &b) in map.behaviors.iter().enumerate() {
                let c = Cell((i % map.width()) as i32, (i / map.width()) as i32);
                let expect = match b {
                    0x54 => Some(Mark::Arrow(EAST)),
                    0x55 => Some(Mark::Arrow(WEST)),
                    0x56 => Some(Mark::Arrow(NORTH)),
                    0x57 => Some(Mark::Arrow(SOUTH)),
                    0x58 => Some(Mark::Stop),
                    _ => None,
                };
                let got = marked.iter().find(|(m, _)| *m == c).map(|(_, k)| *k);
                assert_eq!(got, expect, "{id} {c:?} behaviour {b:#x}");
                want += usize::from(expect.is_some());
            }
            assert_eq!(marked.len(), want, "{id}: a mark on a cell that is no spin or stop tile");
            cells += want;
        }
        assert!(cells >= 100, "the data holds {cells} spin and stop cells");
        // The drawn arrow points the way too: its tip lies on the side of the cell the direction names, the shaft behind it.
        for d in [EAST, WEST, NORTH, SOUTH] {
            let tip = head(d)[2];
            assert_eq!(tip, [d.0 as f32 * 0.38, d.1 as f32 * 0.38], "{d:?}");
            let shaft_centre = shaft(d).iter().fold([0., 0.], |s, p| [s[0] + p[0] / 4., s[1] + p[1] / 4.]);
            assert!((shaft_centre[0] * d.0 as f32 + shaft_centre[1] * d.1 as f32) < 0.);
        }
    }
}

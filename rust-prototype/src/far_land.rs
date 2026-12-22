//! One far ground (BUG-7ea60fd9; reports/design-piers-farland-1222.md, rule F). Past the drawn maps every point has exactly one top: one height lattice that takes
//! each map's ground at the join and blends between maps, eased down to the far sea, with a face only between far land and far sea. Pure: no engine types.

/// A cell of the world, or a corner of cells: corner (i, j) lies at the world position (i - 0.5, j - 0.5).
pub type Cell = (i32, i32);

/// What FireRed says a far cell is (its owner's border block): water is the sea, a tree block lawn with a tree, all else lawn.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Sea,
    Lawn,
    Tree,
}

/// A drawn map as the far ground sees it: its cells (x0, z0, x1, z1, inclusive) and its ground's height at a corner of its outline.
pub struct Owner<'a> {
    pub rect: (i32, i32, i32, i32),
    pub edge: &'a dyn Fn(Cell) -> f32,
}

/// One far land cell: its corner heights (north-west, north-east, south-east, south-west), the map whose look it wears (the nearest), and whether it takes a tree.
#[derive(Clone, PartialEq, Debug)]
pub struct Top {
    pub cell: Cell,
    pub corners: [f32; 4],
    pub owner: usize,
    pub tree: bool,
}

/// The shore face between a far land cell and a far sea cell: its two corners, their heights, and its foot under the sea.
#[derive(Clone, PartialEq, Debug)]
pub struct Face {
    pub ends: [Cell; 2],
    pub top: [f32; 2],
    pub foot: f32,
}

/// How far over the sea a corner `d` cells from it may stand is EASE + d; a face's foot lies FOOT under the sea.
const EASE: f32 = 0.5;
const FOOT: f32 = 0.3;

/// The point of an owner's outline nearest to a corner, and how far it is (cells).
fn nearest(o: &Owner, c: Cell) -> (Cell, f32) {
    let (x0, z0, x1, z1) = o.rect;
    let p = (c.0.clamp(x0, x1 + 1), c.1.clamp(z0, z1 + 1));
    (p, (((c.0 - p.0).pow(2) + (c.1 - p.1).pow(2)) as f32).sqrt())
}

/// The height of the far lattice at a corner.
pub fn corner(owners: &[Owner], far: &dyn Fn(Cell) -> Option<Kind>, c: Cell, sea_y: f32) -> f32 {
    let near: Vec<(Cell, f32, usize)> = owners.iter().enumerate().map(|(i, o)| {
        let (p, d) = nearest(o, c);
        (p, d, i)
    }).collect();
    let joins: Vec<f32> = near.iter().filter(|n| n.1 == 0.0).map(|n| (owners[n.2].edge)(n.0)).collect();
    if !joins.is_empty() {
        return joins.iter().sum::<f32>() / joins.len() as f32;
    }
    let (mut sum, mut weight) = (0.0, 0.0);
    for (p, d, i) in &near {
        let w = 1.0 / (d * d);
        sum += w * (owners[*i].edge)(*p);
        weight += w;
    }
    let h = if weight > 0.0 { sum / weight } else { sea_y + EASE };
    // eased down near the far sea: only sea within reach of the drop can hold the corner lower
    let reach = (h - sea_y - EASE).ceil().max(0.0) as i32 + 1;
    let mut held = h;
    for z in c.1 - reach - 1..c.1 + reach + 1 {
        for x in c.0 - reach - 1..c.0 + reach + 1 {
            if far((x, z)) == Some(Kind::Sea) {
                // from the corner (world x - 0.5) to the cell's square
                let dx = ((x - c.0).max(c.0 - x - 1)).max(0) as f32;
                let dz = ((z - c.1).max(c.1 - z - 1)).max(0) as f32;
                held = held.min(sea_y + EASE + (dx * dx + dz * dz).sqrt());
            }
        }
    }
    held
}

/// The far land of the cells of `bounds` (x0, z0, x1, z1, inclusive). `far` is None for a cell something else draws (a drawn map, a model's own land).
pub fn plan(owners: &[Owner], far: &dyn Fn(Cell) -> Option<Kind>, bounds: (i32, i32, i32, i32), sea_y: f32) -> (Vec<Top>, Vec<Face>) {
    let (x0, z0, x1, z1) = bounds;
    let (mut tops, mut faces) = (Vec::new(), Vec::new());
    for z in z0..=z1 {
        for x in x0..=x1 {
            let kind = match far((x, z)) {
                Some(Kind::Sea) | None => continue,
                Some(k) => k,
            };
            let at = [(x, z), (x + 1, z), (x + 1, z + 1), (x, z + 1)];
            let corners = at.map(|c| corner(owners, far, c, sea_y));
            let owner = (0..owners.len()).min_by(|&a, &b| nearest(&owners[a], (x, z)).1.total_cmp(&nearest(&owners[b], (x, z)).1)).unwrap_or(0);
            tops.push(Top { cell: (x, z), corners, owner, tree: kind == Kind::Tree });
            for ((dx, dz), (a, b)) in [((0, -1), (0, 1)), ((1, 0), (1, 2)), ((0, 1), (2, 3)), ((-1, 0), (3, 0))] {
                if far((x + dx, z + dz)) == Some(Kind::Sea) {
                    faces.push(Face { ends: [at[a], at[b]], top: [corners[a], corners[b]], foot: sea_y - FOOT });
                }
            }
        }
    }
    (tops, faces)
}

#[cfg(test)]
mod tests {
    use super::*;

    const SEA: f32 = -0.5;

    /// A made-up world: a map with a cliff-top edge at 3.0 (cells 0..=9 each way), a map at 1.0 to its east past a gap, the sea 10 cells south.
    fn world() -> (impl Fn(Cell) -> f32, impl Fn(Cell) -> f32, impl Fn(Cell) -> Option<Kind>) {
        let drawn = |c: Cell| (0..=9).contains(&c.1) && ((0..=9).contains(&c.0) || (20..=29).contains(&c.0));
        let far = move |c: Cell| {
            if drawn(c) {
                None
            } else if c.1 >= 20 {
                Some(Kind::Sea)
            } else if c.0 == -3 {
                Some(Kind::Tree)
            } else {
                Some(Kind::Lawn)
            }
        };
        (|_: Cell| 3.0, |_: Cell| 1.0, far)
    }

    #[test]
    fn every_far_cell_has_one_top_or_is_sea_and_neighbours_share_heights() {
        let (high, low, far) = world();
        let owners = [Owner { rect: (0, 0, 9, 9), edge: &high }, Owner { rect: (20, 0, 29, 9), edge: &low }];
        let (tops, _) = plan(&owners, &far, (-8, -8, 36, 30), SEA);
        for z in -8..=30 {
            for x in -8..=36 {
                let land = matches!(far((x, z)), Some(Kind::Lawn | Kind::Tree));
                assert_eq!(tops.iter().filter(|t| t.cell == (x, z)).count(), land as usize, "({x}, {z})");
            }
        }
        for t in &tops {
            if let Some(e) = tops.iter().find(|e| e.cell == (t.cell.0 + 1, t.cell.1)) {
                assert_eq!((t.corners[1], t.corners[2]), (e.corners[0], e.corners[3]));
            }
        }
        assert!(tops.iter().find(|t| t.cell == (-3, 4)).unwrap().tree);
        assert_eq!(tops.iter().find(|t| t.cell == (11, 4)).unwrap().owner, 0, "the nearer map's look");
        assert_eq!(tops.iter().find(|t| t.cell == (18, 4)).unwrap().owner, 1);
    }

    #[test]
    fn the_join_takes_the_maps_height_and_no_step_is_left_between_two_maps() {
        let (high, low, far) = world();
        let owners = [Owner { rect: (0, 0, 9, 9), edge: &high }, Owner { rect: (20, 0, 29, 9), edge: &low }];
        assert!((corner(&owners, &far, (10, 5), SEA) - 3.0).abs() < 0.01);
        assert!((corner(&owners, &far, (20, 5), SEA) - 1.0).abs() < 0.01);
        for x in 10..20 {
            let (a, b) = (corner(&owners, &far, (x, 5), SEA), corner(&owners, &far, (x + 1, 5), SEA));
            assert!(a >= b - 1e-5 && a - b < 0.8, "a slope, no step: {x} {a} {b}");
        }
    }

    #[test]
    fn the_land_is_eased_down_to_the_far_sea_and_a_face_stands_only_there_never_over_a_tile() {
        let (high, low, far) = world();
        let owners = [Owner { rect: (0, 0, 9, 9), edge: &high }, Owner { rect: (20, 0, 29, 9), edge: &low }];
        let (tops, faces) = plan(&owners, &far, (-8, -8, 36, 30), SEA);
        for t in &tops {
            let d = (20 - t.cell.1 - 1).max(0) as f32;
            assert!(t.corners[2] <= SEA + 0.5 + d + 1e-4 && t.corners[3] <= SEA + 0.5 + d + 1e-4, "{:?}", t);
        }
        assert!(!faces.is_empty());
        for f in &faces {
            assert!(f.ends[0].1 == 20 && f.ends[1].1 == 20, "only on the line of the sea");
            assert!((f.foot - (SEA - 0.3)).abs() < 1e-6 && f.top[0] - f.foot <= 1.0 && f.top[1] - f.foot <= 1.0);
        }
    }
}

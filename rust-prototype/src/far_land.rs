//! One far ground (BUG-7ea60fd9; reports/design-piers-farland-1222.md, rule F). Past the drawn maps every point has exactly one top: one height lattice that takes
//! each map's ground at the join and blends between maps, eased down to the far sea, with a face only between far land and far sea. Pure: no engine types.

/// A cell of the world, or a corner of cells: corner (i, j) lies at the world position (i - 0.5, j - 0.5).
pub type Cell = (i32, i32);

/// What FireRed says a far cell is (its owner's border block): water is the sea, a tree block lawn with a tree, all else lawn.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind {
    /// The sea, at its height.
    Sea(f32),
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
/// REACH: sea further off than this holds nothing (no map stands this far over the sea).
const REACH: i32 = 6;
const EASE: f32 = 0.5;
const FOOT: f32 = 0.3;

/// The point of an owner's outline nearest to a corner, and how far it is (cells).
fn nearest(o: &Owner, c: Cell) -> (Cell, f32) {
    let (x0, z0, x1, z1) = o.rect;
    let p = (c.0.clamp(x0, x1 + 1), c.1.clamp(z0, z1 + 1));
    (p, (((c.0 - p.0).pow(2) + (c.1 - p.1).pow(2)) as f32).sqrt())
}

/// The height of the far lattice at a corner.
pub fn corner(owners: &[Owner], far: &dyn Fn(Cell) -> Option<Kind>, c: Cell) -> f32 {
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
    let h = if weight > 0.0 { sum / weight } else { 0.0 };
    // eased down near the far sea: a sea cell d cells off holds the corner at most EASE + d over it
    let mut held = h;
    for z in c.1 - REACH - 1..c.1 + REACH + 1 {
        for x in c.0 - REACH - 1..c.0 + REACH + 1 {
            if let Some(Kind::Sea(sea)) = far((x, z)) {
                // from the corner (world x - 0.5) to the cell's square
                let dx = ((x - c.0).max(c.0 - x - 1)).max(0) as f32;
                let dz = ((z - c.1).max(c.1 - z - 1)).max(0) as f32;
                held = held.min(sea + EASE + (dx * dx + dz * dz).sqrt());
            }
        }
    }
    held
}

/// The shore faces of a land cell with these corner heights (north-west, north-east, south-east, south-west): one on each side that lies on the sea.
pub fn faces(cell: Cell, corners: [f32; 4], far: &dyn Fn(Cell) -> Option<Kind>) -> Vec<Face> {
    let (x, z) = cell;
    let at = [(x, z), (x + 1, z), (x + 1, z + 1), (x, z + 1)];
    let sides = [((0, -1), (0, 1)), ((1, 0), (1, 2)), ((0, 1), (2, 3)), ((-1, 0), (3, 0))];
    sides.iter().filter_map(|&((dx, dz), (a, b))| match far((x + dx, z + dz)) {
        Some(Kind::Sea(sea)) if corners[a].max(corners[b]) > sea - FOOT => Some(Face { ends: [at[a], at[b]], top: [corners[a], corners[b]], foot: sea - FOOT }),
        _ => None,
    }).collect()
}

/// The far land of the cells of `bounds` (x0, z0, x1, z1, inclusive). `far` is None for a cell something else draws (a drawn map, a model's own land).
pub fn plan(owners: &[Owner], far: &dyn Fn(Cell) -> Option<Kind>, bounds: (i32, i32, i32, i32)) -> (Vec<Top>, Vec<Face>) {
    let (x0, z0, x1, z1) = bounds;
    let (mut tops, mut shore) = (Vec::new(), Vec::new());
    for z in z0..=z1 {
        for x in x0..=x1 {
            let kind = match far((x, z)) {
                Some(Kind::Sea(_)) | None => continue,
                Some(k) => k,
            };
            let corners = [(x, z), (x + 1, z), (x + 1, z + 1), (x, z + 1)].map(|c| corner(owners, far, c));
            let owner = (0..owners.len()).min_by(|&a, &b| nearest(&owners[a], (x, z)).1.total_cmp(&nearest(&owners[b], (x, z)).1)).unwrap_or(0);
            shore.extend(faces((x, z), corners, far));
            tops.push(Top { cell: (x, z), corners, owner, tree: kind == Kind::Tree });
        }
    }
    (tops, shore)
}

/// Past `bounds` the land goes on flat to `to` cells off, so that no end of it is seen: a strip from each land cell on the bounds' edge, at its two corners'
/// heights all the way out (neighbouring strips share their sides), and a flat square past each land corner. Each piece: the cell it goes on from and its four
/// corners as world positions, north-west, north-east, south-east, south-west. `height` is the lattice's height at a corner.
pub fn outer(bounds: (i32, i32, i32, i32), to: f32, far: &dyn Fn(Cell) -> Option<Kind>, height: &mut dyn FnMut(Cell) -> f32) -> Vec<(Cell, [[f32; 3]; 4])> {
    let (x0, z0, x1, z1) = bounds;
    let land = |c: Cell| matches!(far(c), Some(Kind::Lawn | Kind::Tree));
    let w = |c: i32| c as f32 - 0.5;
    let mut out = Vec::new();
    for x in x0..=x1 {
        for (z, line, end) in [(z0, z0, w(z0) - to), (z1, z1 + 1, w(z1 + 1) + to)] {
            if land((x, z)) {
                let (a, b) = (height((x, line)), height((x + 1, line)));
                let (near, far_z) = (w(line), end);
                let (n, s) = if far_z < near { (far_z, near) } else { (near, far_z) };
                out.push(((x, z), [[w(x), a, n], [w(x + 1), b, n], [w(x + 1), b, s], [w(x), a, s]]));
            }
        }
    }
    for z in z0..=z1 {
        for (x, line, end) in [(x0, x0, w(x0) - to), (x1, x1 + 1, w(x1 + 1) + to)] {
            if land((x, z)) {
                let (a, b) = (height((line, z)), height((line, z + 1)));
                let near = w(line);
                let (l, r) = if end < near { (end, near) } else { (near, end) };
                out.push(((x, z), [[l, a, w(z)], [r, a, w(z)], [r, b, w(z + 1)], [l, b, w(z + 1)]]));
            }
        }
    }
    for (x, cx, ex) in [(x0, x0, -to), (x1, x1 + 1, to)] {
        for (z, cz, ez) in [(z0, z0, -to), (z1, z1 + 1, to)] {
            if land((x, z)) {
                let h = height((cx, cz));
                let (l, r) = (w(cx).min(w(cx) + ex), w(cx).max(w(cx) + ex));
                let (n, s) = (w(cz).min(w(cz) + ez), w(cz).max(w(cz) + ez));
                out.push(((x, z), [[l, h, n], [r, h, n], [r, h, s], [l, h, s]]));
            }
        }
    }
    out
}

/// A map's model has land of its own past an edge (`reach`: tiles for each row of the west and east sides or column of the north and south ones, and its height
/// there): the whole cells it covers, and the height of the lattice at each corner where it ends. `rect` is the map's cells.
pub fn model_land(rect: (i32, i32, i32, i32), reach: &[(char, Vec<(f32, f32)>)], lift: f32) -> (Vec<Cell>, Vec<(Cell, f32)>) {
    let (x0, z0, x1, z1) = rect;
    let (mut covered, mut ends) = (Vec::new(), std::collections::BTreeMap::<Cell, (f32, f32)>::new());
    for (side, rows) in reach {
        for (r, &(tiles, height)) in rows.iter().enumerate() {
            let (n, r) = (tiles.floor() as i32, r as i32);
            if n < 1 {
                continue;
            }
            let (cells, corners): (Vec<Cell>, [Cell; 2]) = match side {
                'w' => ((x0 - n..x0).map(|x| (x, z0 + r)).collect(), [(x0 - n, z0 + r), (x0 - n, z0 + r + 1)]),
                'e' => ((x1 + 1..x1 + 1 + n).map(|x| (x, z0 + r)).collect(), [(x1 + 1 + n, z0 + r), (x1 + 1 + n, z0 + r + 1)]),
                'n' => ((z0 - n..z0).map(|z| (x0 + r, z)).collect(), [(x0 + r, z0 - n), (x0 + r + 1, z0 - n)]),
                _ => ((z1 + 1..z1 + 1 + n).map(|z| (x0 + r, z)).collect(), [(x0 + r, z1 + 1 + n), (x0 + r + 1, z1 + 1 + n)]),
            };
            covered.extend(cells);
            for c in corners {
                let e = ends.entry(c).or_insert((0.0, 0.0));
                *e = (e.0 + height + lift, e.1 + 1.0);
            }
        }
    }
    (covered, ends.into_iter().map(|(c, (sum, n))| (c, sum / n)).collect())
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
                Some(Kind::Sea(SEA))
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
        let (tops, _) = plan(&owners, &far, (-8, -8, 36, 30));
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
        assert!((corner(&owners, &far, (10, 5)) - 3.0).abs() < 0.01);
        assert!((corner(&owners, &far, (20, 5)) - 1.0).abs() < 0.01);
        for x in 10..20 {
            let (a, b) = (corner(&owners, &far, (x, 5)), corner(&owners, &far, (x + 1, 5)));
            assert!(a >= b - 1e-5 && a - b < 0.8, "a slope, no step: {x} {a} {b}");
        }
    }

    #[test]
    fn the_land_is_eased_down_to_the_far_sea_and_a_face_stands_only_there_never_over_a_tile() {
        let (high, low, far) = world();
        let owners = [Owner { rect: (0, 0, 9, 9), edge: &high }, Owner { rect: (20, 0, 29, 9), edge: &low }];
        let (tops, faces) = plan(&owners, &far, (-8, -8, 36, 30));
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

    #[test]
    fn a_models_own_land_takes_its_cells_and_the_far_ground_joins_at_its_end() {
        let (covered, ends) = model_land((0, 0, 3, 2), &[('w', vec![(5.25, 0.5), (5.25, 0.7), (0.0, 0.0)])], 1.0);
        assert_eq!(covered.len(), 10);
        assert!(covered.contains(&(-5, 0)) && covered.contains(&(-1, 1)) && !covered.contains(&(-6, 0)) && !covered.contains(&(-1, 2)));
        assert_eq!(ends.iter().map(|e| e.0).collect::<Vec<_>>(), vec![(-5, 0), (-5, 1), (-5, 2)]);
        assert!((ends[0].1 - 1.5).abs() < 1e-6 && (ends[1].1 - 1.6).abs() < 1e-6 && (ends[2].1 - 1.7).abs() < 1e-6);
    }

    #[test]
    fn past_the_bounds_the_land_goes_on_flat_with_shared_sides() {
        let (_, _, far) = world();
        let mut height = |c: Cell| (c.0 + 2 * c.1) as f32 * 0.1;
        let out = outer((-4, -4, 4, -1), 100.0, &far, &mut height);
        assert_eq!(out.len(), 2 * 9 + 2 * 4 + 4);
        let north = |x: i32| out.iter().find(|p| p.0 == (x, -4) && p.1[0][2] < -50.0 && p.1[0][0] == x as f32 - 0.5).unwrap().1;
        assert_eq!((north(0)[1][1], north(0)[2][1]), (north(1)[0][1], north(1)[3][1]), "two strips share their side");
        assert!((north(0)[0][1] - north(0)[3][1]).abs() < 1e-6, "flat all the way out");
    }
}

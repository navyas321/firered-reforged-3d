//! one-sea (BUG-18d92d0a, family S of 12-22): the game lays ONE sea in the world's frame, one level, one picture, over the sea cells of the maps in
//! view and past every sea border out to the far distance. Every point of it is under exactly one quad.

/// A map in view, placed in the world's frame (tiles). `open`: its border is the sea. `wet(x, z)`: its own cell (x, z) is sea.
pub(crate) struct SeaMap<'a> {
    pub at: (i32, i32),
    pub w: i32,
    pub h: i32,
    pub open: bool,
    pub wet: &'a dyn Fn(i32, i32) -> bool,
}

impl SeaMap<'_> {
    /// Tiles from the cell to the map (0 inside it).
    fn off(&self, x: i32, z: i32) -> i32 {
        let dx = (self.at.0 - x).max(x - (self.at.0 + self.w - 1)).max(0);
        let dz = (self.at.1 - z).max(z - (self.at.1 + self.h - 1)).max(0);
        dx.max(dz)
    }
    /// Whether the square of `size` cells from (x, z) shares a cell with the map, and whether it lies wholly in it.
    fn meets(&self, x: i32, z: i32, size: i32) -> (bool, bool) {
        let (ax, az, bx, bz) = (self.at.0, self.at.1, self.at.0 + self.w, self.at.1 + self.h);
        (x < bx && x + size > ax && z < bz && z + size > az, x >= ax && x + size <= bx && z >= az && z + size <= bz)
    }
}

/// The nearest map to a cell and the distance; the first of the list on a tie.
fn nearest<'m, 'a>(maps: &'m [SeaMap<'a>], x: i32, z: i32) -> Option<(&'m SeaMap<'a>, i32)> {
    maps.iter().map(|m| (m, m.off(x, z))).min_by_key(|p| p.1)
}

/// Whether every cell of a square that meets no map is sea, or every one is not: the maps that can be nearest to some cell of it are all of one kind.
/// None where they are not.
fn outside(maps: &[SeaMap], x: i32, z: i32, size: i32) -> Option<bool> {
    // the distance is convex, so a map is farthest from the square at one of its corners
    let far = |m: &SeaMap| [(0, 0), (1, 0), (0, 1), (1, 1)].iter().map(|&(i, k)| m.off(x + i * (size - 1), z + k * (size - 1))).max().unwrap_or(0);
    let near = |m: &SeaMap| (m.at.0 - (x + size - 1)).max(x - (m.at.0 + m.w - 1)).max(m.at.1 - (z + size - 1)).max(z - (m.at.1 + m.h - 1)).max(0);
    let best = maps.iter().map(far).min()?;
    let mut kinds = maps.iter().filter(|m| near(m) <= best).map(|m| m.open);
    let first = kinds.next()?;
    kinds.all(|k| k == first).then_some(first)
}

/// The squares of one kind that tile the square of `size` cells from (x, z): each either all sea (kept) or all not.
fn square(maps: &[SeaMap], x: i32, z: i32, size: i32, out: &mut Vec<(i32, i32, i32)>) {
    let inside = maps.iter().find(|m| m.meets(x, z, size).0);
    let sea = match inside {
        Some(m) if m.meets(x, z, size).1 => {
            let first = (m.wet)(x - m.at.0, z - m.at.1);
            let same = (0..size).all(|i| (0..size).all(|j| (m.wet)(x - m.at.0 + i, z - m.at.1 + j) == first));
            same.then_some(first)
        }
        Some(_) => None,
        None if size == 1 => nearest(maps, x, z).map(|(m, _)| m.open),
        None => outside(maps, x, z, size),
    };
    match sea {
        Some(true) => out.push((x, z, size)),
        Some(false) => {}
        None => {
            let half = size / 2;
            for (i, j) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                square(maps, x + i * half, z + j * half, half, out);
            }
        }
    }
}

/// The sea's quads: positions at `level` in the world's frame (cell (x, z) covers x - 0.5 .. x + 0.5) and the triangles, up side to the sky,
/// reaching at least `far` tiles past the first map.
pub(crate) fn one_sea(maps: &[SeaMap], far: i32, level: f32) -> (Vec<[f32; 3]>, Vec<u32>) {
    let (mut pos, mut idx, mut squares) = (Vec::new(), Vec::new(), Vec::new());
    if let Some(first) = maps.first() {
        let size = ((far * 2 + first.w.max(first.h)) as u32).next_power_of_two() as i32;
        square(maps, first.at.0 + first.w / 2 - size / 2, first.at.1 + first.h / 2 - size / 2, size, &mut squares);
    }
    for (x, z, size) in squares {
        let n = pos.len() as u32;
        let (x0, z0, x1, z1) = (x as f32 - 0.5, z as f32 - 0.5, (x + size) as f32 - 0.5, (z + size) as f32 - 0.5);
        pos.extend([[x0, level, z0], [x0, level, z1], [x1, level, z1], [x1, level, z0]]);
        idx.extend([n, n + 1, n + 2, n, n + 2, n + 3]);
    }
    (pos, idx)
}


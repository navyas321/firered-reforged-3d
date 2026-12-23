//! What blocks you is seen (BL-3045, D-156, D-162): on a map drawn with Let's Go's own area model, the
//! model's fences and signs are put where FireRed's fence and sign cells are. Let's Go's town is not laid
//! out on FireRed's grid: Pallet Town's fence by the sign is 2.35 tiles long and stands 1.4 tiles north of
//! FireRed's four fence cells, which left a tile at each end blocking the player with nothing drawn.
//!
//! Each fence part is moved onto the run of FireRed fence cells it belongs to and, where the run is longer
//! than the part, repeated; the copies are fitted evenly so the fence starts and ends exactly with the run.
//! A sign is moved onto its FireRed cell. Nothing is invented: the model's own parts, moved and repeated.
//! The pure rules (`runs`, `best_run`, `spans`, `nearest_sign`) began in the build session's parked work.
//!
//! It runs once per spawned scene, after its meshes have their bounds. The model's own units are
//! centimetres under a root scaled by a hundredth, so every move is worked out in the world and then taken
//! into the part's parent's space.
use bevy::camera::primitives::Aabb;
use bevy::math::Affine3A;
use bevy::prelude::*;
use firered_native_prototype::{Cell, Map};

/// FireRed's fence metatiles (the ones `presentation.rs` paints white in the plain look).
pub const FENCES: [u16; 5] = [0xe7, 0xec, 0xed, 0x284, 0x287];
/// A part belongs to a run or a sign cell only when it is this near (tiles).
const REACH: f32 = 2.0;

/// A straight run of FireRed fence cells: along x (a row) or along z (a column).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Run {
    pub along_x: bool,
    /// The row (along x) or column (along z) the run lies on.
    pub line: i32,
    /// First and last cell along the run.
    pub from: i32,
    pub to: i32,
}

impl Run {
    /// Where the run starts and ends in tiles (cell edges).
    pub fn edges(&self) -> (f32, f32) {
        (self.from as f32 - 0.5, self.to as f32 + 0.5)
    }
}

/// Every straight run of FireRed's solid fence cells on a map, rows first; a lone cell is a run along x
/// unless fence continues above or below it.
pub fn runs(map: &Map) -> Vec<Run> {
    let fence = |c: Cell| map.in_bounds(c) && !map.terrain_walkable(c) && FENCES.contains(&(map.cell(c) & 0x3ff));
    let (w, h) = (map.width() as i32, map.height() as i32);
    let mut out = Vec::new();
    for z in 0..h {
        let mut x = 0;
        while x < w {
            if fence(Cell(x, z)) {
                let start = x;
                while x + 1 < w && fence(Cell(x + 1, z)) {
                    x += 1;
                }
                let lone = start == x && (fence(Cell(x, z - 1)) || fence(Cell(x, z + 1)));
                if !lone {
                    out.push(Run { along_x: true, line: z, from: start, to: x });
                }
            }
            x += 1;
        }
    }
    let in_row = |out: &[Run], x: i32, z: i32| out.iter().any(|r| r.along_x && r.line == z && (r.from..=r.to).contains(&x));
    for x in 0..w {
        let mut z = 0;
        while z < h {
            if fence(Cell(x, z)) && !in_row(&out, x, z) {
                let start = z;
                while z + 1 < h && fence(Cell(x, z + 1)) && !in_row(&out, x, z + 1) {
                    z += 1;
                }
                out.push(Run { along_x: false, line: x, from: start, to: z });
            }
            z += 1;
        }
    }
    out
}

/// A part's footprint on the map, in tiles: its line (centre across), its start and end along.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Footprint {
    pub along_x: bool,
    pub line: f32,
    pub start: f32,
    pub end: f32,
}

/// The run a part belongs to: same direction, line within REACH, overlapping or nearest along. None when
/// no FireRed fence is near: a Let's Go fence where FireRed has none stays where it is.
pub fn best_run(part: &Footprint, runs: &[Run]) -> Option<usize> {
    runs.iter()
        .enumerate()
        .filter(|(_, r)| r.along_x == part.along_x)
        .map(|(i, r)| {
            let (a, b) = r.edges();
            let gap = if part.end < a { a - part.end } else if part.start > b { part.start - b } else { 0. };
            (i, gap + (r.line as f32 - part.line).abs())
        })
        .filter(|(_, d)| *d <= REACH)
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(i, _)| i)
}

/// How a part of `part_len` tiles covers a run exactly: as many whole copies as it takes, each stretched
/// or squeezed by the same factor so that together they start and end with the run. Returns the factor and
/// each copy's start along the run. One part never grows by more than half or shrinks below two thirds.
pub fn spans(part_len: f32, run: &Run) -> (f32, Vec<f32>) {
    let (a, b) = run.edges();
    let want = b - a;
    let part = part_len.max(0.1);
    // The count whose factor is nearest one.
    let n = (1..=64usize).min_by(|x, y| ((want / (*x as f32 * part)).ln().abs()).total_cmp(&(want / (*y as f32 * part)).ln().abs())).unwrap_or(1);
    let factor = (want / (n as f32 * part)).clamp(0.66, 1.5);
    let each = want / n as f32;
    (factor, (0..n).map(|k| a + k as f32 * each).collect())
}

/// The FireRed sign cell a sign part belongs to: the nearest within REACH of its centre.
pub fn nearest_sign(centre: (f32, f32), signs: &[Cell]) -> Option<Cell> {
    signs
        .iter()
        .map(|c| (*c, ((c.0 as f32 - centre.0).powi(2) + (c.1 as f32 - centre.1).powi(2)).sqrt()))
        .filter(|(_, d)| *d <= REACH)
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(c, _)| c)
}

/// A scene whose parts have been fitted, with the first child it had then. The engine spawns a scene's
/// parts again when the scene's file finishes loading its pieces (seen in a hidden run: the parts' ids
/// change once, early), and those fresh parts are unfitted; a different first child means "fit again".
/// That respawn is also why a change made in the first frames never showed.
#[derive(Component)]
pub(super) struct Fitted(Option<Entity>);
/// A copy of a fence part that the fit added.
#[derive(Component)]
pub(super) struct FitCopy;

/// The world box of a mesh entity (the area models are not rotated, so its corners suffice).
fn world_box(aabb: &Aabb, at: &GlobalTransform) -> (Vec3, Vec3) {
    let (c, h) = (Vec3::from(aabb.center), Vec3::from(aabb.half_extents));
    let (a, b) = (at.transform_point(c - h), at.transform_point(c + h));
    (a.min(b), a.max(b))
}

/// How far a part carried from `from` to `to` (map-local x, z) must rise or sink to stand on the ground there as it stood on the ground
/// where it was: the model's fences and signs are moved over the plan by `fit`, and the ground under the new place is not the ground
/// under the old one (C39: fences and signs left floating or sunk on a slope).
pub fn reseat(ground: &dyn Fn(f32, f32) -> f32, from: (f32, f32), to: (f32, f32)) -> f32 {
    ground(to.0, to.1) - ground(from.0, from.1)
}

/// Fits each spawned Let's Go area scene once its meshes have their bounds.
pub(super) fn fit(
    mut c: Commands,
    s: Res<super::Simulation>,
    scenery: Res<super::models::Scenery>,
    roots: Query<(Entity, &super::presentation::LetsGoScene, &GlobalTransform, Option<&Fitted>)>,
    children: Query<&Children>,
    parts: Query<(&Name, &GlobalTransform, &Transform, Option<&Aabb>, &ChildOf), With<Mesh3d>>,
    globals: Query<&GlobalTransform>,
) {
    for (root, scene, root_at, fitted) in &roots {
        let first = children.get(root).ok().and_then(|kids| kids.first().copied());
        if fitted.is_some_and(|f| f.0 == first) {
            continue;
        }
        let Some(map) = s.world.maps.iter().find(|m| m.id == scene.0) else {
            c.entity(root).try_insert(Fitted(first));
            continue;
        };
        // Every fence and sign mesh under this root; wait until the scene is there and measured.
        let planned = scenery.heights.get(&map.id).is_some_and(|h| h.fences_planned);
        let mut found = Vec::new();
        let mut stack = vec![root];
        let mut any_mesh = false;
        let mut unmeasured = false;
        while let Some(e) = stack.pop() {
            if let Ok(kids) = children.get(e) {
                stack.extend(kids.iter());
            }
            if let Ok((name, at, local, aabb, parent)) = parts.get(e) {
                any_mesh = true;
                let fence = name.as_str().contains("|fence") && !planned;      // fences-one-rule: a planned map's fences stand where the import laid them
                let sign = name.as_str().contains("signboard");
                if fence || sign {
                    match aabb {
                        Some(aabb) => found.push((e, name.as_str().to_string(), fence, world_box(aabb, at), *local, parent.parent())),
                        None => unmeasured = true,
                    }
                }
            }
        }
        if !any_mesh || unmeasured {
            continue;
        }
        c.entity(root).try_insert(Fitted(first));
        let origin = root_at.translation();
        let ground = |x: f32, z: f32| scenery.ground(true, &map.id, x, z);
        let all_runs = runs(map);
        let signs: Vec<Cell> = map.signs.iter().map(|s| s.at).collect();
        let mut covered: Vec<usize> = Vec::new();
        let mut signs_used: Vec<Cell> = Vec::new();
        // Longest parts first: the part that covers a run is the one that needs the fewest copies.
        found.sort_by(|a, b| (b.3.1 - b.3.0).max_element().total_cmp(&(a.3.1 - a.3.0).max_element()));
        for (e, name, fence, (lo, hi), local, parent) in found {
            let Ok(parent_at) = globals.get(parent) else { continue };
            let to_parent = parent_at.affine().inverse();
            let in_world = parent_at.affine() * local.compute_affine();
            let place = |world_move: Affine3A| Transform::from_matrix(Mat4::from(to_parent * world_move * in_world));
            let (lo, hi) = (lo - origin, hi - origin);
            if !fence {
                let centre = ((lo.x + hi.x) / 2., (lo.z + hi.z) / 2.);
                // The import already stands a sign on its cell (BL-3101, tools/letsgo/world_fit.py): it stays, with
                // its other parts round it.
                if signs.iter().any(|c| (c.0 as f32 - centre.0).abs() <= 0.5 && (c.1 as f32 - centre.1).abs() <= 0.5) {
                    continue;
                }
                let free: Vec<Cell> = signs.iter().copied().filter(|c| !signs_used.contains(c)).collect();
                if let Some(cell) = nearest_sign(centre, &free) {
                    signs_used.push(cell);
                    let by = Vec3::new(cell.0 as f32 - centre.0, reseat(&ground, centre, (cell.0 as f32, cell.1 as f32)), cell.1 as f32 - centre.1);
                    c.entity(e).try_insert(place(Affine3A::from_translation(by)));
                }
                continue;
            }
            let along_x = hi.x - lo.x >= hi.z - lo.z;
            let fp = if along_x {
                Footprint { along_x, line: (lo.z + hi.z) / 2., start: lo.x, end: hi.x }
            } else {
                Footprint { along_x, line: (lo.x + hi.x) / 2., start: lo.z, end: hi.z }
            };
            let Some(i) = best_run(&fp, &all_runs) else { continue };
            if covered.contains(&i) {
                // Its run is already covered by a longer part and its copies.
                c.entity(e).try_insert(Visibility::Hidden);
                continue;
            }
            covered.push(i);
            let run = all_runs[i];
            let (factor, starts) = spans(fp.end - fp.start, &run);
            // In the world: stretch along the run about the part's own start, then carry that start to the
            // copy's place on the run's line.
            let start_world = if along_x { Vec3::new(fp.start, 0., fp.line) } else { Vec3::new(fp.line, 0., fp.start) } + origin;
            let scale = if along_x { Vec3::new(factor, 1., 1.) } else { Vec3::new(1., 1., factor) };
            for (k, at) in starts.iter().enumerate() {
                let goal = if along_x { Vec3::new(*at, 0., run.line as f32) } else { Vec3::new(run.line as f32, 0., *at) } + origin;
                // On the ground at its middle: the part keeps its own height above the ground it stood on.
                let half = (fp.end - fp.start) / 2.;
                let mid = |along: f32, line: f32, len: f32| if along_x { (along + len, line) } else { (line, along + len) };
                let rise = reseat(&ground, mid(fp.start, fp.line, half), mid(*at, run.line as f32, half * factor));
                let world_move = Affine3A::from_translation(goal + Vec3::Y * rise) * Affine3A::from_scale(scale) * Affine3A::from_translation(-start_world);
                if k == 0 {
                    c.entity(e).try_insert(place(world_move));
                } else {
                    c.entity(e).clone_and_spawn().insert((place(world_move), ChildOf(parent), FitCopy, Name::new(format!("{name} copy {k}"))));
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_moved_part_keeps_its_height_above_the_ground_it_lands_on() {
        // A slope rising 0.3 a tile along x: a fence carried four tiles east rises 1.2, one carried west sinks, one along z stays.
        let slope = |x: f32, _z: f32| 0.3 * x;
        assert!((reseat(&slope, (2., 5.), (6., 5.)) - 1.2).abs() < 1e-5);
        assert!((reseat(&slope, (6., 5.), (2., 9.)) + 1.2).abs() < 1e-5);
        assert_eq!(reseat(&slope, (3., 5.), (3., 8.)), 0.);
    }

    #[test]
    fn a_part_finds_its_run_and_its_copies_cover_it_exactly() {
        let row = Run { along_x: true, line: 11, from: 5, to: 8 };
        let lab = Run { along_x: true, line: 16, from: 13, to: 15 };
        let column = Run { along_x: false, line: 2, from: 0, to: 9 };
        let runs = [row, lab, column];
        // Pallet's fence by the sign: 1.4 tiles north of row 11 and short at the west end.
        let fence01 = Footprint { along_x: true, line: 9.6, start: 6.05, end: 8.40 };
        assert_eq!(best_run(&fence01, &runs), Some(0));
        // The lab's fence, 0.85 south of row 16.
        assert_eq!(best_run(&Footprint { along_x: true, line: 16.85, start: 13.4, end: 16.13 }, &runs), Some(1));
        // A fence far from any FireRed fence stays where it is; a row part never takes a column.
        assert_eq!(best_run(&Footprint { along_x: true, line: 30., start: 0., end: 3. }, &runs), None);
        assert_eq!(best_run(&Footprint { along_x: true, line: 5., start: 1.6, end: 2.4 }, &[column]), None);
        // Row 11 is four tiles (4.5 to 8.5): two parts of 2.35, each squeezed to two tiles.
        let (factor, starts) = spans(2.35, &row);
        assert_eq!(starts.len(), 2);
        assert!((starts[0] - 4.5).abs() < 1e-5 && (starts[1] - 6.5).abs() < 1e-5);
        assert!((factor * 2.35 * 2. - 4.0).abs() < 1e-4, "together they are exactly the run: {factor}");
        // A part a little longer than its run is one part, squeezed to it.
        let (factor, starts) = spans(3.15, &lab);
        assert_eq!(starts, vec![12.5]);
        assert!((factor * 3.15 - 3.0).abs() < 1e-4);
        // A long run takes as many copies as bring the factor nearest one.
        let (factor, starts) = spans(2.35, &Run { along_x: true, line: 0, from: 0, to: 9 });
        assert_eq!(starts.len(), 4);
        assert!((factor * 2.35 * 4. - 10.).abs() < 1e-3);
    }

    #[test]
    fn a_sign_goes_to_the_nearest_firered_sign_cell_within_reach() {
        let signs = [Cell(16, 16), Cell(4, 7), Cell(13, 7), Cell(9, 11), Cell(5, 14)];
        assert_eq!(nearest_sign((9.3, 9.65), &signs), Some(Cell(9, 11)), "Pallet's town board");
        assert_eq!(nearest_sign((17.14, 16.7), &signs), Some(Cell(16, 16)), "the lab's sign");
        assert_eq!(nearest_sign((20., 3.), &signs), None, "nothing near: it stays");
    }
}

//! The one sight test of a battle outdoors (D-1815, step 2): whether a lens sees what a view must show, on the real faces of the zone's
//! model, its pieces and the drawn neighbours (`world_zone::solid_triangles`), in the drawn place's frame (tiles, y up). Cells cannot
//! say it: a treetop or an arch over a cell is not in a low line.

use bevy::math::Vec3;
use std::collections::{HashMap, HashSet};

/// Faces further than this from the battle are not kept.
pub const AROUND: f32 = 24.;
/// (a) No face lies this close to the eye.
const EYE_ROOM: f32 = 0.6;
/// (a) The ground is at least this far under the eye.
const EYE_HEIGHT: f32 = 0.5;
/// (b) The heights of one to be shown that the lens must see.
const PARTS: [f32; 3] = [0.1, 0.5, 0.9];
/// (c) Each line through the picture runs this far free.
const PICTURE_FREE: f32 = 3.;
/// (c) Where those lines go through the picture, from its middle (-1 to 1 across and up): 0.1, 0.3, 0.5, 0.7 and 0.9 of the way
/// across and 0.15, 0.40 and 0.65 of the way down, above the text box (which begins at 0.74).
const ACROSS: [f32; 5] = [-0.8, -0.4, 0., 0.4, 0.8];
const DOWN: [f32; 3] = [0.7, 0.2, -0.3];
const ASPECT: f32 = 16. / 9.;

/// One that stands on the battle's ground: a fighter or a person.
#[derive(Clone, Copy, Debug)]
pub struct Stand {
    pub feet: Vec3,
    pub height: f32,
    pub radius: f32,
}

impl Stand {
    /// Whether the line from `a` to `b` passes through this one's upright body.
    fn crosses(&self, a: Vec3, b: Vec3) -> bool {
        let (d, from) = (b - a, a - self.feet);
        let (flat, out) = (d.x * d.x + d.z * d.z, from.x * d.x + from.z * d.z);
        let beyond = from.x * from.x + from.z * from.z - self.radius * self.radius;
        let (mut low, mut high) = if flat < 1e-9 {
            if beyond > 0. { return false }
            (0., 1.)
        } else {
            let under = out * out - flat * beyond;
            if under < 0. { return false }
            ((-out - under.sqrt()) / flat, (-out + under.sqrt()) / flat)
        };
        (low, high) = (low.max(0.), high.min(1.));
        if low > high { return false }
        let (y0, y1) = (from.y + d.y * low, from.y + d.y * high);
        y0.max(y1) >= 0. && y0.min(y1) <= self.height
    }
}

/// A view: where the lens is, what it looks at, its angle top to bottom in degrees.
#[derive(Clone, Copy, Debug)]
pub struct View {
    pub eye: Vec3,
    pub look: Vec3,
    pub lens: f32,
}

/// The faces about a battle, kept by the cells their spread covers.
pub struct Sight {
    faces: Vec<[Vec3; 3]>,
    cells: HashMap<(i32, i32), Vec<u32>>,
}

impl Sight {
    pub fn new(faces: impl IntoIterator<Item = [[f32; 3]; 3]>, about: Vec3) -> Self {
        let mut sight = Sight { faces: Vec::new(), cells: HashMap::new() };
        for face in faces {
            let t = face.map(Vec3::from_array);
            let (low, high) = (t[0].min(t[1]).min(t[2]), t[0].max(t[1]).max(t[2]));
            let out = Vec3::new(about.x.clamp(low.x, high.x) - about.x, 0., about.z.clamp(low.z, high.z) - about.z);
            if out.length() > AROUND { continue }
            let id = sight.faces.len() as u32;
            sight.faces.push(t);
            // (a ground quad wider than the kept ring is filed only within it)
            let cell = |v: f32, mid: f32| (v.clamp(mid - AROUND - 1., mid + AROUND + 1.)).floor() as i32;
            for z in cell(low.z, about.z)..=cell(high.z, about.z) {
                for x in cell(low.x, about.x)..=cell(high.x, about.x) {
                    sight.cells.entry((x, z)).or_default().push(id);
                }
            }
        }
        sight
    }

    /// The faces filed in any cell of the box round `a` and `b`, `by` wider, each once.
    fn by(&self, a: Vec3, b: Vec3, by: f32) -> impl Iterator<Item = &[Vec3; 3]> {
        let (low, high) = (a.min(b) - Vec3::splat(by), a.max(b) + Vec3::splat(by));
        let mut seen = HashSet::new();
        (low.z.floor() as i32..=high.z.floor() as i32)
            .flat_map(move |z| (low.x.floor() as i32..=high.x.floor() as i32).map(move |x| (x, z)))
            .flat_map(move |c| self.cells.get(&c).into_iter().flatten())
            .filter(move |id| seen.insert(**id))
            .map(|id| &self.faces[*id as usize])
    }

    /// Whether any face crosses the line from `a` to `b`.
    pub fn crosses(&self, a: Vec3, b: Vec3) -> bool {
        self.by(a, b, 0.).any(|t| through(a, b, t))
    }

    /// Whether any face lies within `room` of `p`.
    pub fn near(&self, p: Vec3, room: f32) -> bool {
        self.by(p, p, room).any(|t| nearest(p, t).distance(p) <= room)
    }

    /// Whether `view` is clear: (a) the eye has room and stands over `floor`, the ground's height under it; (b) it sees the foot,
    /// middle and head of each of `shown` past every face and every other of `bodies`; (c) nothing stands close in the picture.
    pub fn clear(&self, view: View, shown: &[Stand], bodies: &[Stand], floor: f32) -> bool {
        self.clear_with(view, shown, &[], bodies, floor)
    }

    /// `clear`, with `points` that nothing may hide either (a ball has no height to take three of).
    pub fn clear_with(&self, view: View, shown: &[Stand], points: &[Vec3], bodies: &[Stand], floor: f32) -> bool {
        if view.eye.y - floor < EYE_HEIGHT || self.near(view.eye, EYE_ROOM) {
            return false;
        }
        let seen = shown.iter().all(|one| {
            PARTS.iter().all(|k| {
                let to = one.feet + Vec3::Y * one.height * *k;
                !self.crosses(view.eye, to) && bodies.iter().all(|b| b.feet.distance(one.feet) < 0.01 || !b.crosses(view.eye, to))
            })
        });
        let pointed = points.iter().all(|to| !self.crosses(view.eye, *to) && bodies.iter().all(|b| !b.crosses(view.eye, *to)));
        seen && pointed && picture(view).all(|to| !self.crosses(view.eye, to))
    }
}

/// The search for a view that will do (D-1815, step 3): `first` itself, else turned about its look point 8 degrees at a time to 72
/// either side, raised 0.4 m at a time to 1.6, drawn in to 0.85 and 0.7 of its distance; the cheapest first (one turn, rise or draw
/// costs one). None where no place will do.
pub fn search(first: View, will_do: impl Fn(View) -> bool) -> Option<View> {
    let mut places = Vec::new();
    for turn in -9i32..=9 {
        for rise in 0..5u32 {
            for (draw, near) in [1., 0.85, 0.7].into_iter().enumerate() {
                places.push((turn.unsigned_abs() + rise + draw as u32, turn, rise, near));
            }
        }
    }
    places.sort_by_key(|p| p.0);
    places.into_iter().map(|(_, turn, rise, near)| {
        let out = (first.eye - first.look) * near;
        let (sin, cos) = (turn as f32 * 8.0f32).to_radians().sin_cos();
        let turned = Vec3::new(out.x * cos + out.z * sin, out.y + rise as f32 * 0.4, out.z * cos - out.x * sin);
        View { eye: first.look + turned, ..first }
    })
    .find(|v| will_do(*v))
}

/// The two points of a ball resting on ground at `spot`: its middle, and 0.3 m over that, where it jumps when it shakes or opens.
pub fn ball_points(spot: Vec3) -> [Vec3; 2] {
    [spot + Vec3::Y * 0.1, spot + Vec3::Y * 0.4]
}

/// A move's cuts, each its own view or none that is clear: one that fails is shown from `home` alone; when two or more fail the whole
/// move is (one view held is better than cutting in and out of it).
pub fn held_cuts<T: Copy>(found: &[Option<T>], home: T) -> Vec<T> {
    let failed = found.iter().filter(|f| f.is_none()).count();
    found.iter().map(|f| if failed >= 2 { home } else { f.unwrap_or(home) }).collect()
}

/// The ends of the 15 lines through the picture, each `PICTURE_FREE` from the eye.
fn picture(view: View) -> impl Iterator<Item = Vec3> {
    let ahead = (view.look - view.eye).normalize();
    let right = ahead.cross(Vec3::Y).normalize();
    let up = right.cross(ahead);
    let half = (view.lens.to_radians() / 2.).tan();
    DOWN.iter().flat_map(move |v| ACROSS.iter().map(move |u| view.eye + (ahead + right * *u * half * ASPECT + up * *v * half).normalize() * PICTURE_FREE))
}

/// Whether the line from `a` to `b` goes through the triangle.
fn through(a: Vec3, b: Vec3, t: &[Vec3; 3]) -> bool {
    let (d, e1, e2) = (b - a, t[1] - t[0], t[2] - t[0]);
    let p = d.cross(e2);
    let det = e1.dot(p);
    if det.abs() < 1e-9 { return false }
    let s = a - t[0];
    let u = s.dot(p) / det;
    let q = s.cross(e1);
    let v = d.dot(q) / det;
    let w = e2.dot(q) / det;
    u >= 0. && v >= 0. && u + v <= 1. && (0. ..=1.).contains(&w)
}

/// The triangle's point nearest to `p`.
fn nearest(p: Vec3, t: &[Vec3; 3]) -> Vec3 {
    let (e1, e2) = (t[1] - t[0], t[2] - t[0]);
    let n = e1.cross(e2);
    if n.length_squared() > 1e-12 {
        let on = p - n * ((p - t[0]).dot(n) / n.length_squared());
        let inside = (0..3).all(|i| (t[(i + 1) % 3] - t[i]).cross(on - t[i]).dot(n) >= 0.);
        if inside { return on }
    }
    (0..3)
        .map(|i| {
            let (from, edge) = (t[i], t[(i + 1) % 3] - t[i]);
            from + edge * ((p - from).dot(edge) / edge.length_squared().max(1e-12)).clamp(0., 1.)
        })
        .min_by(|a, b| a.distance(p).total_cmp(&b.distance(p)))
        .unwrap_or(t[0])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn quad(a: Vec3, b: Vec3, c: Vec3, d: Vec3) -> [[[f32; 3]; 3]; 2] {
        [[a.to_array(), b.to_array(), c.to_array()], [a.to_array(), c.to_array(), d.to_array()]]
    }
    /// The faces of an upright box from `low` to `high`.
    fn block(low: Vec3, high: Vec3) -> Vec<[[f32; 3]; 3]> {
        let at = |x: bool, y: bool, z: bool| Vec3::new(if x { high.x } else { low.x }, if y { high.y } else { low.y }, if z { high.z } else { low.z });
        let (f, t) = (false, true);
        [
            quad(at(f, f, f), at(t, f, f), at(t, t, f), at(f, t, f)),
            quad(at(f, f, t), at(t, f, t), at(t, t, t), at(f, t, t)),
            quad(at(f, f, f), at(f, f, t), at(f, t, t), at(f, t, f)),
            quad(at(t, f, f), at(t, f, t), at(t, t, t), at(t, t, f)),
            quad(at(f, t, f), at(t, t, f), at(t, t, t), at(f, t, t)),
        ]
        .concat()
    }
    const EYE: Vec3 = Vec3::new(0., 1.5, 6.);
    const VIEW: View = View { eye: EYE, look: Vec3::new(0., 0.45, -1.), lens: 42. };
    fn mon(z: f32, height: f32) -> Stand {
        Stand { feet: Vec3::new(0., 0., z), height, radius: 0.4 }
    }
    /// Whether the home view over these faces is clear.
    fn sees(faces: Vec<[[f32; 3]; 3]>, shown: &[Stand]) -> bool {
        Sight::new(faces, Vec3::ZERO).clear(VIEW, shown, shown, 0.)
    }

    /// The design's numbers: the eye looking straight along its line to the foe, a block 1 by 1 by 3 m centred 2 m ahead.
    #[test]
    fn a_block_before_the_lens_hides_and_one_beside_does_not() {
        let foe = mon(-2.2, 0.7);
        let view = View { eye: EYE, look: foe.feet + Vec3::Y * 0.35, lens: 42. };
        let seen = |sight: &Sight| PARTS.iter().all(|k| !sight.crosses(EYE, foe.feet + Vec3::Y * foe.height * *k));
        let by = |aside: f32| Sight::new(block(Vec3::new(aside - 0.5, 0., 3.5), Vec3::new(aside + 0.5, 3., 4.5)), Vec3::ZERO);
        assert!(Sight::new(Vec::new(), Vec3::ZERO).clear(view, &[foe], &[foe], 0.), "an open field");
        assert!(!seen(&by(0.)) && !by(0.).clear(view, &[foe], &[foe], 0.), "on the line");
        assert!(seen(&by(1.)) && !by(1.).clear(view, &[foe], &[foe], 0.), "1 m beside: the foe is seen, the picture is not free");
        assert!(by(2.).clear(view, &[foe], &[foe], 0.), "2 m beside: 15 of 15 lines free");
    }

    #[test]
    fn a_bank_that_hides_only_the_foe_s_feet_is_not_clear() {
        let foe = mon(-2.2, 1.8);
        let bank = Sight::new(block(Vec3::new(-3., 0., -1.2), Vec3::new(3., 1., -1.)), Vec3::ZERO);
        let part = |k: f32| foe.feet + Vec3::Y * foe.height * k;
        assert!(bank.crosses(EYE, part(0.1)) && !bank.crosses(EYE, part(0.9)));
        assert!(!bank.clear(VIEW, &[foe], &[foe], 0.));
    }

    #[test]
    fn a_leaf_roof_over_the_row_hides_nothing() {
        let roof = quad(Vec3::new(-8., 3., -8.), Vec3::new(8., 3., -8.), Vec3::new(8., 3., 8.), Vec3::new(-8., 3., 8.)).concat();
        assert!(sees(roof, &[mon(3.9, 1.6), mon(1.6, 0.6), mon(-2.2, 0.7)].map(|mut s| { s.feet.x = if s.feet.z == 3.9 { -0.9 } else { s.feet.z * 0.2 }; s })));
    }

    #[test]
    fn a_hidden_view_is_searched_cheapest_first() {
        let foe = [mon(-2.2, 0.7)];
        let open = Sight::new(Vec::new(), Vec3::ZERO);
        let found = search(VIEW, |v| open.clear(v, &foe, &foe, 0.)).unwrap();
        assert_eq!(found.eye, EYE, "a clear first place stays");
        let post = Sight::new(block(Vec3::new(-0.3, 0., 3.), Vec3::new(0.3, 3., 3.4)), Vec3::ZERO);
        let found = search(VIEW, |v| post.clear(v, &foe, &foe, 0.)).unwrap();
        assert!(found.eye != EYE && post.clear(found, &foe, &foe, 0.) && found.eye.distance(VIEW.look) > 0.69 * EYE.distance(VIEW.look), "{found:?}");
        assert!(search(VIEW, |_| false).is_none());
    }

    /// Step 4: a wall 1 m beside the user; a view from behind it is turned until it sees, or there is none.
    #[test]
    fn a_side_view_never_stands_behind_a_wall_beside_the_user() {
        let (user, target) = (mon(1.6, 0.6), mon(-2.2, 0.7));
        let wall = Sight::new(block(Vec3::new(1., 0., 0.), Vec3::new(1.2, 3., 5.)), Vec3::ZERO);
        let first = View { eye: Vec3::new(2.2, 1., 3.), look: Vec3::new(0., 0.4, 0.), lens: 42. };
        assert!(!wall.clear(first, &[user, target], &[user, target], 0.), "from behind the wall");
        if let Some(found) = search(first, |v| wall.clear(v, &[user, target], &[user, target], 0.)) {
            assert!(PARTS.iter().all(|k| !wall.crosses(found.eye, user.feet + Vec3::Y * user.height * *k)), "{found:?}");
            assert!(found.eye.x < 1., "not behind it: {found:?}");
        }
    }

    /// Step 4: the foe's person's own shot with a block on the line to his middle.
    #[test]
    fn a_blocked_pose_shot_is_searched_until_it_sees_him() {
        let him = mon(-4.5, 1.6);
        let pose = View { eye: Vec3::new(0., 0.8, -0.66), look: him.feet + Vec3::Y * 0.8, lens: 42. };
        let block_ = Sight::new(block(Vec3::new(-0.5, 0., -3.), Vec3::new(0.5, 3., -2.)), Vec3::ZERO);
        assert!(!block_.clear(pose, &[him], &[him], 0.));
        if let Some(found) = search(pose, |v| block_.clear(v, &[him], &[him], 0.)) {
            assert!(PARTS.iter().all(|k| !block_.crosses(found.eye, him.feet + Vec3::Y * him.height * *k)), "{found:?}");
        }
    }

    /// Step 4: a 0.5 m bank between the catch's eye and the ball.
    #[test]
    fn a_catch_sees_both_points_of_the_ball() {
        let spot = Vec3::new(0., 0., -2.2);
        let bank = Sight::new(block(Vec3::new(-3., 0., -1.6), Vec3::new(3., 0.5, -1.4)), Vec3::ZERO);
        let low = View { eye: Vec3::new(0., 0.6, 0.), look: spot, lens: 30. };
        let points = ball_points(spot);
        assert!(!bank.clear_with(low, &[], &points, &[], 0.), "the bank hides the resting ball");
        let found = search(low, |v| bank.clear_with(v, &[], &points, &[], 0.)).expect("raised, it is seen");
        assert!(points.iter().all(|p| !bank.crosses(found.eye, *p)), "{found:?}");
    }

    #[test]
    fn one_failing_cut_is_replaced_alone_and_two_put_the_move_on_the_home_view() {
        assert_eq!(held_cuts(&[Some(1), None, Some(3)], 0), [1, 0, 3]);
        assert_eq!(held_cuts(&[Some(1), None, None], 0), [0, 0, 0]);
        assert_eq!(held_cuts(&[Some(1), Some(2), Some(3)], 0), [1, 2, 3]);
    }

    #[test]
    fn the_eye_keeps_clear_of_faces_and_ground_and_of_other_bodies() {
        let foe = mon(-2.2, 0.7);
        let near = Sight::new(block(Vec3::new(0.4, 0., 5.8), Vec3::new(1., 3., 6.2)), Vec3::ZERO);
        assert!(near.near(EYE, EYE_ROOM) && !near.clear(VIEW, &[foe], &[foe], 0.), "a post at the lens");
        let open = Sight::new(Vec::new(), Vec3::ZERO);
        assert!(!open.clear(VIEW, &[foe], &[foe], 1.2), "the ground 0.3 m under the eye");
        let person = Stand { feet: Vec3::new(0., 0., 1.), height: 1.6, radius: 0.35 };
        assert!(!open.clear(VIEW, &[foe], &[foe, person], 0.), "a person between the lens and the foe");
        assert!(open.clear(VIEW, &[person], &[foe, person], 0.));
    }
}

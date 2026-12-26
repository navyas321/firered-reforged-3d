//! The one sight test of a battle outdoors (D-1815, step 2): whether a lens sees what a view must show, on the real faces of the zone's
//! model, its pieces and the drawn neighbours (`world_zone::solid_triangles`), in the drawn place's frame (tiles, y up). Cells cannot
//! say it: a treetop or an arch over a cell is not in a low line.

use bevy::math::{Vec2, Vec3};
use std::collections::{HashMap, HashSet};

/// Faces further than this from the battle are not kept.
pub const AROUND: f32 = 24.;
/// (a) No face lies this close to the eye.
const EYE_ROOM: f32 = 0.6;
/// (a) The ground is at least this far under the eye.
const EYE_HEIGHT: f32 = 0.5;
/// How far over the battlers' floor a face may stand and still be that floor, under a sliding camera.
const LEVEL: f32 = 0.05;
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
    pub fn crosses(&self, a: Vec3, b: Vec3) -> bool {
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

/// The share of the picture a body may take in a move's shot that is not placed by it. Ours: Let's Go's figure was not found.
pub const CROWD: f32 = 0.15;

/// The share of the picture the box round a drawn body takes: `reach` either side of its feet, `top` high. 1 with the eye inside it.
pub fn share(view: View, feet: Vec3, reach: f32, top: f32) -> f32 {
    let out = view.eye - feet;
    if Vec2::new(out.x, out.z).length() < reach && out.y >= 0. && out.y <= top {
        return 1.;
    }
    let ahead = (view.look - view.eye).normalize();
    let right = ahead.cross(Vec3::Y).normalize();
    let up = right.cross(ahead);
    let half = (view.lens.to_radians() / 2.).tan();
    if (feet + Vec3::Y * 0.5 * top - view.eye).dot(ahead) <= 0. {
        return 0.;
    }
    let (mut low, mut high) = (Vec2::ONE, -Vec2::ONE);
    for (side, rise) in [(-reach, 0.), (reach, 0.), (-reach, top), (reach, top)] {
        let v = feet + right * side + Vec3::Y * rise - view.eye;
        let far = v.dot(ahead).max(0.1) * half;
        let at = Vec2::new(v.dot(right) / (far * ASPECT), v.dot(up) / far).clamp(-Vec2::ONE, Vec2::ONE);
        (low, high) = (low.min(at), high.max(at));
    }
    ((high.x - low.x) * (high.y - low.y) / 4.).max(0.)
}

/// Whether someone not shown by a view, nearer the eye than all who are, takes more than `CROWD` of its picture (a hat or a net
/// at the edge crosses no line to anyone and still fills the near part).
fn near_body_takes(view: View, cast: &[Stand], framed: &[Stand], bodies: &[Stand]) -> bool {
    let far = |one: &Stand| view.eye.distance(one.feet + Vec3::Y * one.height * 0.5);
    let nearest = cast.iter().map(far).fold(f32::MAX, f32::min);
    let counted = |b: &Stand| cast.iter().chain(framed).all(|one| one.feet.distance(b.feet) >= 0.01);
    bodies.iter().any(|b| counted(b) && far(b) < nearest && share(view, b.feet, b.radius, b.height) > CROWD)
}

/// Whether a body a shot is not placed by spoils it: nearer the eye than the middle of `own` (the one it is placed by, which is
/// never measured), it takes more than `crowd` of the picture or stands across a line to `own`'s foot, middle or head.
pub fn crowded(view: View, own: Stand, others: &[Stand], crowd: f32) -> bool {
    let near = view.eye.distance(own.feet + Vec3::Y * own.height * 0.5);
    others.iter().any(|o| {
        view.eye.distance(o.feet + Vec3::Y * o.height * 0.5) < near
            && (share(view, o.feet, o.radius, o.height) > crowd || PARTS.iter().any(|k| o.crosses(view.eye, own.feet + Vec3::Y * own.height * *k)))
    })
}

/// How a move's cut is shown.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Taken {
    /// As the move's file has it.
    Stands,
    /// By the other camera of its pair.
    Pair,
    /// Turned about the one it is placed by, this many degrees.
    Turned(f32),
    /// On the battle's home view.
    Home,
}

/// The order a move's cut goes: the file's shot, the other camera of its pair, the shot turned about `about` (smallest turn
/// first; the file's distance, height and lens kept), the home view. Each is asked by the same `passes`.
pub fn taken(shot: &[View], pair: Option<&[View]>, about: Vec3, stands: impl Fn(&[View]) -> bool, other: impl Fn(&[View]) -> bool) -> Taken {
    if stands(shot) {
        return Taken::Stands;
    }
    if pair.is_some_and(&other) {
        return Taken::Pair;
    }
    turns().filter(|d| *d != 0.).find(|d| other(&turned(shot, about, *d))).map_or(Taken::Home, Taken::Turned)
}

/// Whether `view` has the whole of `one` in its picture (a close-up need not: then nothing is asked of another view that
/// the file's own did not give).
pub fn holds_whole(view: View, one: Stand) -> bool {
    PARTS.iter().all(|k| in_picture(view, one.feet + Vec3::Y * one.height * *k))
}

/// What was taken for the cut in hand: decided once, when the cut is made, and kept whatever moves after it.
pub struct Cut<K>(Option<(K, Taken)>);

impl<K> Default for Cut<K> {
    fn default() -> Self {
        Cut(None)
    }
}

impl<K: PartialEq + Copy> Cut<K> {
    pub fn hold(&mut self, key: K, decide: impl FnOnce() -> Taken) -> Taken {
        match self.0 {
            Some((held, taken)) if held == key => taken,
            _ => {
                let taken = decide();
                self.0 = Some((key, taken));
                taken
            }
        }
    }

    pub fn clear(&mut self) {
        self.0 = None;
    }
}

/// The faces about a battle, kept by the cells their spread covers.
#[derive(Default)]
pub struct Sight {
    faces: Vec<[Vec3; 3]>,
    /// The piece each face belongs to; 0 for what is never hidden.
    of: Vec<u32>,
    cells: HashMap<(i32, i32), Vec<u32>>,
    /// Where each hideable piece stands, from number 1 on.
    stands: Vec<Vec3>,
    /// The tall-grass blocks standing on each cell, by their piece numbers.
    grass: HashMap<(i32, i32), Vec<u32>>,
}

/// The cells a cast stands on: each cell whose square one's body reaches into.
pub fn cells_under(cast: &[Stand]) -> Vec<(i32, i32)> {
    let mut cells = Vec::new();
    for one in cast {
        let span = |v: f32| (v - one.radius).round() as i32..=(v + one.radius).round() as i32;
        for x in span(one.feet.x) {
            for z in span(one.feet.z) {
                let near = |v: f32, c: i32| v.clamp(c as f32 - 0.5, c as f32 + 0.5) - v;
                if near(one.feet.x, x).hypot(near(one.feet.z, z)) < one.radius {
                    cells.push((x, z));
                }
            }
        }
    }
    cells.sort_unstable();
    cells.dedup();
    cells
}

/// A refused shot is turned by this many degrees at a time, to nine of them either side.
const TURN: f32 = 8.;
/// The turns a refused shot is tried at, in order: as it stands, then the smallest first, either way.
pub fn turns() -> impl Iterator<Item = f32> {
    (0..=9i32).flat_map(|k| [k, -k].into_iter().take(if k == 0 { 1 } else { 2 })).map(|k| k as f32 * TURN)
}

impl Sight {
    pub fn new(faces: impl IntoIterator<Item = [[f32; 3]; 3]>, about: Vec3) -> Self {
        let mut sight = Sight::default();
        sight.add(faces, about, 0);
        sight
    }

    /// More faces that stand (a piece's).
    pub fn add_faces(&mut self, faces: impl IntoIterator<Item = [[f32; 3]; 3]>, about: Vec3) {
        self.add(faces, about, 0);
    }

    /// A piece of tall grass at `at`: one solid block over its cell, from its foot to its tuft top, which is not there for a cast
    /// that stands on the cell (the grass is cleared under them for the battle).
    pub fn add_grass(&mut self, faces: &[[[f32; 3]; 3]], at: Vec3, about: Vec3) {
        let heights = faces.iter().flatten().map(|v| v[1]);
        let (foot, top) = heights.fold((f32::MAX, f32::MIN), |(low, high), y| (low.min(y), high.max(y)));
        if top <= foot {
            return;
        }
        let cell = (at.x.round() as i32, at.z.round() as i32);
        let corner = |x: f32, y: f32, z: f32| [cell.0 as f32 + x, y, cell.1 as f32 + z];
        let side = |a: (f32, f32), b: (f32, f32)| [corner(a.0, foot, a.1), corner(b.0, foot, b.1), corner(b.0, top, b.1), corner(a.0, top, a.1)];
        let lid = [corner(-0.5, top, -0.5), corner(0.5, top, -0.5), corner(0.5, top, 0.5), corner(-0.5, top, 0.5)];
        let round = [(-0.5, -0.5), (0.5, -0.5), (0.5, 0.5), (-0.5, 0.5)];
        let quads = (0..4).map(|i| side(round[i], round[(i + 1) % 4])).chain([lid]);
        self.stands.push(at);
        let id = self.stands.len() as u32;
        self.grass.entry(cell).or_default().push(id);
        self.add(quads.flat_map(|q| [[q[0], q[1], q[2]], [q[0], q[2], q[3]]]), about, id);
    }

    /// The grass blocks on `cells`.
    fn blocks_on(&self, cells: &[(i32, i32)]) -> Vec<u32> {
        cells.iter().flat_map(|c| self.grass.get(c).into_iter().flatten().copied()).collect()
    }

    /// Where the tall-grass pieces on `cells` stand: what is not drawn while a cast stands there.
    pub fn grass_on(&self, cells: &[(i32, i32)]) -> Vec<Vec3> {
        self.blocks_on(cells).into_iter().map(|id| self.piece_at(id)).collect()
    }

    /// Where the grass piece `id` stands.
    pub fn piece_at(&self, id: u32) -> Vec3 {
        self.stands[id as usize - 1]
    }

    fn add(&mut self, faces: impl IntoIterator<Item = [[f32; 3]; 3]>, about: Vec3, piece: u32) {
        let sight = self;
        for face in faces {
            let t = face.map(Vec3::from_array);
            let (low, high) = (t[0].min(t[1]).min(t[2]), t[0].max(t[1]).max(t[2]));
            let out = Vec3::new(about.x.clamp(low.x, high.x) - about.x, 0., about.z.clamp(low.z, high.z) - about.z);
            if out.length() > AROUND { continue }
            let id = sight.faces.len() as u32;
            sight.faces.push(t);
            sight.of.push(piece);
            // (a ground quad wider than the kept ring is filed only within it)
            let cell = |v: f32, mid: f32| (v.clamp(mid - AROUND - 1., mid + AROUND + 1.)).floor() as i32;
            for z in cell(low.z, about.z)..=cell(high.z, about.z) {
                for x in cell(low.x, about.x)..=cell(high.x, about.x) {
                    sight.cells.entry((x, z)).or_default().push(id);
                }
            }
        }
    }

    /// The faces filed in any cell of the box round `a` and `b`, `by` wider, each once.
    fn ids_by(&self, a: Vec3, b: Vec3, by: f32) -> impl Iterator<Item = u32> + '_ {
        let (low, high) = (a.min(b) - Vec3::splat(by), a.max(b) + Vec3::splat(by));
        let mut seen = HashSet::new();
        (low.z.floor() as i32..=high.z.floor() as i32)
            .flat_map(move |z| (low.x.floor() as i32..=high.x.floor() as i32).map(move |x| (x, z)))
            .flat_map(move |c| self.cells.get(&c).into_iter().flatten())
            .filter(move |id| seen.insert(**id))
            .copied()
    }

    /// Whether any face crosses the line from `a` to `b`.
    pub fn crosses(&self, a: Vec3, b: Vec3) -> bool {
        self.crosses_off(a, b, &[])
    }

    /// `crosses` with the pieces `off` taken away.
    fn crosses_off(&self, a: Vec3, b: Vec3, off: &[u32]) -> bool {
        self.ids_by(a, b, 0.).any(|id| !off.contains(&self.of[id as usize]) && through(a, b, &self.faces[id as usize]))
    }

    /// Whether any face lies within `room` of `p`.
    pub fn near(&self, p: Vec3, room: f32) -> bool {
        self.near_off(p, room, &[])
    }

    fn near_off(&self, p: Vec3, room: f32, off: &[u32]) -> bool {
        self.ids_by(p, p, room).any(|id| !off.contains(&self.of[id as usize]) && nearest(p, &self.faces[id as usize]).distance(p) <= room)
    }

    /// Whether `view` is clear: (a) the eye has room and stands over `floor`, the ground's height under it; (b) it sees the foot,
    /// middle and head of each of `shown` past every face and every other of `bodies`; (c) nothing stands close in the picture.
    pub fn clear(&self, view: View, shown: &[Stand], bodies: &[Stand], floor: f32) -> bool {
        self.clear_with(view, shown, &[], bodies, floor)
    }

    /// `clear`, with `points` that nothing may hide either (a ball has no height to take three of).
    pub fn clear_with(&self, view: View, shown: &[Stand], points: &[Vec3], bodies: &[Stand], floor: f32) -> bool {
        self.clear_off(view, shown, points, bodies, floor, &[])
    }

    /// `clear_with` with the pieces `off` taken away.
    pub fn clear_off(&self, view: View, shown: &[Stand], points: &[Vec3], bodies: &[Stand], floor: f32, off: &[u32]) -> bool {
        let off = [off, &self.blocks_on(&cells_under(shown))].concat();
        self.sees(view.eye, shown, points, bodies, floor, &off) && self.picture_free(view, &off)
    }

    /// (a) and (b): the eye has room and sees what it must.
    pub fn sees(&self, eye: Vec3, shown: &[Stand], points: &[Vec3], bodies: &[Stand], floor: f32, off: &[u32]) -> bool {
        let off = [off, &self.blocks_on(&cells_under(shown))].concat();
        if eye.y - floor < EYE_HEIGHT || self.near_off(eye, EYE_ROOM, &off) {
            return false;
        }
        self.sees_past(eye, shown, points, bodies, &off)
    }

    /// (b) alone.
    fn sees_past(&self, eye: Vec3, shown: &[Stand], points: &[Vec3], bodies: &[Stand], off: &[u32]) -> bool {
        let seen = shown.iter().all(|one| {
            PARTS.iter().all(|k| {
                let to = one.feet + Vec3::Y * one.height * *k;
                !self.crosses_off(eye, to, off) && bodies.iter().all(|b| b.feet.distance(one.feet) < 0.01 || !b.crosses(eye, to))
            })
        });
        seen && points.iter().all(|to| !self.crosses_off(eye, *to, off) && bodies.iter().all(|b| !b.crosses(eye, *to)))
    }

    /// (c): nothing stands close in the picture.
    pub fn picture_free(&self, view: View, off: &[u32]) -> bool {
        picture(view).all(|to| !self.crosses_off(view.eye, to, off))
    }

    /// Whether a shot may be shown: at every frame of the eye as drawn, each of `cast` is in the picture (foot, middle and head);
    /// the eye has room, ground under it and no face between it and the last frame's eye; its lines to each of `cast` pass every
    /// face and every other of `bodies`; and nothing stands close in the picture.
    pub fn shot(&self, frames: &[View], cast: &[Stand], bodies: &[Stand], floor: f32) -> bool {
        self.shot_with(frames, cast, &[], &[], bodies, floor)
    }

    /// `shot`, with `points` that are in the picture and seen as well (a ball has no height to take three of).
    /// `framed`: those the view is also of without having to hold them whole (a clip's thrower once the ball is open): their share
    /// of the picture is not counted against it.
    pub fn shot_with(&self, frames: &[View], cast: &[Stand], points: &[Vec3], framed: &[Stand], bodies: &[Stand], floor: f32) -> bool {
        let off = self.blocks_on(&cells_under(cast));
        frames.iter().enumerate().all(|(i, v)| {
            cast.iter().all(|one| PARTS.iter().all(|k| in_picture(*v, one.feet + Vec3::Y * one.height * *k)))
                && points.iter().all(|p| in_picture(*v, *p))
                && self.lens_stands(v.eye, floor, &off)
                && (i == 0 || !self.crosses_off(frames[i - 1].eye, v.eye, &off))
                && self.sees_past(v.eye, cast, points, bodies, &off)
                && self.picture_free_over(*v, floor, &off)
                && !near_body_takes(*v, cast, framed, bodies)
        })
    }

    /// Whether a move's own shot may be shown as its file has it: at every frame of the eye as drawn the eye stands, crosses no
    /// face from the frame before, and no nearer body of `others` crowds it (`crowded`). `own`, whom the file places the shot by,
    /// is never measured.
    pub fn shot_by(&self, frames: &[View], own: Stand, others: &[Stand], floor: f32) -> bool {
        frames.iter().enumerate().all(|(i, v)| {
            self.lens_stands(v.eye, floor, &[]) && (i == 0 || !self.crosses_off(frames[i - 1].eye, v.eye, &[])) && !crowded(*v, own, others, CROWD)
        })
    }

    /// The order a refused shot goes: each of `clips` in turn (the one asked first, then the others allowed of its kind), as it
    /// stands and then turned about `middle`, the smallest turn first. Which clip and how far turned; None where none passes, and
    /// then the wide view is shown, which passed when the place was chosen. Nothing untested is ever shown.
    pub fn choose(&self, clips: &[Vec<View>], middle: Vec3, cast: &[Stand], bodies: &[Stand], floor: f32) -> Option<(usize, f32)> {
        self.choose_with(clips, middle, cast, &[], bodies, floor)
    }

    /// `choose`, with `points` as `shot_with` takes them.
    pub fn choose_with(&self, clips: &[Vec<View>], middle: Vec3, cast: &[Stand], points: &[Vec3], bodies: &[Stand], floor: f32) -> Option<(usize, f32)> {
        clips.iter().enumerate().find_map(|(i, clip)| {
            turns()
                .find(|degrees| self.shot_with(&turned(clip, middle, *degrees), cast, points, &[], bodies, floor))
                .map(|degrees| (i, degrees))
        })
    }

    /// Whether any face that stands over the floor passes `test`.
    fn over_floor(&self, a: Vec3, b: Vec3, by: f32, floor: f32, off: &[u32], test: impl Fn(&[Vec3; 3]) -> bool) -> bool {
        self.ids_by(a, b, by).filter(|id| !off.contains(&self.of[*id as usize])).any(|id| {
            let face = &self.faces[id as usize];
            face.iter().any(|v| v.y > floor + LEVEL) && test(face)
        })
    }

    /// (a) for a sliding lens: a low one (under `EYE_HEIGHT`) has nothing over the floor's level under it, a higher one has
    /// `EYE_HEIGHT` of air under it; and nothing but the floor is within `EYE_ROOM`.
    fn lens_stands(&self, eye: Vec3, floor: f32, off: &[u32]) -> bool {
        let under = |from: f32, to: f32| self.crosses_off(Vec3::new(eye.x, from, eye.z), Vec3::new(eye.x, to, eye.z), off);
        let risen = if eye.y - floor < EYE_HEIGHT { under(floor + EYE_ROOM, floor + LEVEL) } else { under(eye.y, eye.y - EYE_HEIGHT) };
        eye.y > floor + LEVEL && !risen && !self.over_floor(eye, eye, EYE_ROOM, floor, off, |face| nearest(eye, face).distance(eye) <= EYE_ROOM)
    }

    /// `picture_free`, the floor itself apart.
    fn picture_free_over(&self, view: View, floor: f32, off: &[u32]) -> bool {
        picture(view).all(|to| !self.over_floor(view.eye, to, 0., floor, off, |face| through(view.eye, to, face)))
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

/// `clip` turned about the upright line through `about`.
pub fn turned(clip: &[View], about: Vec3, degrees: f32) -> Vec<View> {
    let (sin, cos) = degrees.to_radians().sin_cos();
    let turn = |p: Vec3| {
        let out = p - about;
        about + Vec3::new(out.x * cos + out.z * sin, out.y, out.z * cos - out.x * sin)
    };
    clip.iter().map(|v| View { eye: turn(v.eye), look: turn(v.look), lens: v.lens }).collect()
}

/// Whether `p` lies inside the picture of `view`.
fn in_picture(view: View, p: Vec3) -> bool {
    let ahead = (view.look - view.eye).normalize();
    let right = ahead.cross(Vec3::Y).normalize();
    let up = right.cross(ahead);
    let half = (view.lens.to_radians() / 2.).tan();
    let to = p - view.eye;
    let far = to.dot(ahead);
    far > 0. && to.dot(right).abs() <= far * half * ASPECT && to.dot(up).abs() <= far * half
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
    /// The two things a slide is asked at every frame, as `shot_with` asks them: the lens has room and ground, and sees each.
    fn slides(sight: &Sight, frames: &[View], shown: &[Stand]) -> bool {
        frames.iter().all(|v| sight.lens_stands(v.eye, 0., &[]) && sight.sees_past(v.eye, shown, &[], &[], &[]))
    }
    /// A trainer's hat and net close at the picture's edge, on no line to anyone shown, spoiled a view the test let through: the
    /// share a near body takes was asked of a move's own camera only.
    #[test]
    fn a_near_body_at_the_edge_spoils_any_view() {
        let eye = View { eye: Vec3::new(0., 1.2, 0.), look: Vec3::new(0., 0.9, -6.), lens: 42. };
        let cast = [mon(-6., 1.)];
        let near = Stand { feet: Vec3::new(-0.9, 0., -1.6), height: 1.7, radius: 0.4 };
        let far = Stand { feet: Vec3::new(-0.9, 0., -9.), ..near };
        let shown = |other: Stand| Sight::default().shot(&[eye], &cast, &[cast[0], other], 0.);
        assert!(share(eye, near.feet, near.radius, near.height) > CROWD, "the set-up's body is a big one");
        assert!(shown(far), "a body behind the one shown");
        assert!(!shown(near), "a body close before the lens");
        assert!(Sight::default().shot_with(&[eye], &cast, &[], &[near], &[cast[0], near], 0.), "the one the view frames is never counted");
    }

    /// Whether the home view over these faces is clear.
    fn sees(faces: Vec<[[f32; 3]; 3]>, shown: &[Stand]) -> bool {
        Sight::new(faces, Vec3::ZERO).clear(VIEW, shown, shown, 0.)
    }

    /// The design's numbers: the eye looking straight along its line to the foe, a block 1 by 1 by 3 m centred 2 m ahead.
    /// BUG-5e1a7b8f (EGG BOMB by EXEGGUTOR): the eye stood outside the body's box and the body filled the lower left of the picture.
    #[test]
    fn a_big_box_beside_the_eye_takes_more_than_its_share() {
        let eye = View { eye: Vec3::new(0., 1.2, 0.), look: Vec3::new(0., 1.2, -5.), lens: 42. };
        let by = |z: f32| share(eye, Vec3::new(-1.99, 0., z), 1.49, 1.83);
        assert!(by(-2.) > CROWD, "half a metre beside the line of the lens: {}", by(-2.));
        assert!(by(-30.) < CROWD, "far off: {}", by(-30.));
        assert_eq!(by(2.), 0., "behind the eye");
        assert_eq!(share(eye, Vec3::new(0.5, 0., 0.), 1.49, 1.83), 1., "the eye inside it");
    }

    #[test]
    fn only_a_nearer_body_that_is_not_the_shot_s_own_crowds_it() {
        let eye = View { eye: Vec3::new(0., 1.2, 0.), look: Vec3::new(0., 0.9, -6.), lens: 42. };
        let at = |x: f32, z: f32, radius: f32, height: f32| Stand { feet: Vec3::new(x, 0., z), height, radius };
        let own = at(0., -6., 0.5, 1.);
        assert!(!crowded(eye, own, &[], CROWD), "the shot's own is never measured");
        assert!(crowded(eye, own, &[at(-1.99, -2., 1.49, 1.83)], CROWD), "a big one beside the lens");
        assert!(!crowded(eye, own, &[at(-1.99, -12., 1.49, 1.83)], CROWD), "behind the one the shot is by");
        assert!(crowded(eye, own, &[at(0., -3., 0.2, 1.7)], CROWD), "a small one across the line to it");
    }

    /// EGG BOMB by EXEGGUTOR: the file places the shot by the target; the eye stands 1.4 m behind the user and 2 m aside,
    /// outside its box, and the user fills the lower left. A move's own shot is asked nothing about that today.
    #[test]
    fn egg_bomb_s_shot_with_the_user_across_it_is_not_shown() {
        let stand = |z: f32, height: f32, radius: f32| Stand { feet: Vec3::new(0., 0., z), height, radius };
        let target = stand(-2.2, 2.1, 1.2);
        let view = View { eye: Vec3::new(2., 1.5, 3.), look: Vec3::new(0., 1., -2.2), lens: 34.5 };
        let open = Sight::new(Vec::new(), Vec3::ZERO);
        let user = stand(1.6, 1.83, 1.49);
        assert!(share(view, user.feet, user.radius, user.height) > CROWD);
        assert!(!open.shot_by(&[view], target, &[user], 0.));
        let clear = |clip: &[View]| open.shot_by(clip, target, &[user], 0.);
        let other = taken(&[view], None, target.feet + Vec3::Y * 1.05, clear, clear);
        assert!(matches!(other, Taken::Turned(_)), "turned about the target until the user is out of it: {other:?}");
    }

    /// DISABLE (50.json, frame 106, camera 112): the target's back large before the lens is the file's own shot.
    #[test]
    fn disable_s_shot_over_the_target_s_shoulder_stands() {
        let stand = |z: f32| Stand { feet: Vec3::new(0., 0., z), height: 1.6, radius: 1. };
        let (user, target) = (stand(1.6), stand(-2.2));
        let view = View { eye: Vec3::new(2.2, 1.1, -5.7), look: Vec3::new(-0.8, 0.6, 0.8), lens: 34.5 };
        let open = Sight::new(Vec::new(), Vec3::ZERO);
        assert!(share(view, target.feet, target.radius, target.height) > CROWD, "it is large on purpose");
        let clear = |clip: &[View]| open.shot_by(clip, target, &[user], 0.);
        assert_eq!(taken(&[view], None, target.feet + Vec3::Y * 0.8, clear, clear), Taken::Stands);
        assert!(!open.shot_by(&[view], user, &[target], 0.), "were it not the one the shot is placed by");
    }

    #[test]
    fn a_cut_keeps_what_was_taken_when_it_was_made() {
        let mut cut = Cut::default();
        assert_eq!(cut.hold(1, || Taken::Turned(24.)), Taken::Turned(24.));
        assert_eq!(cut.hold(1, || Taken::Stands), Taken::Turned(24.), "a body that moved off does not move the eye back");
        assert_eq!(cut.hold(2, || Taken::Stands), Taken::Stands, "the next cut is asked anew");
    }

    #[test]
    fn a_crowded_cut_goes_to_its_pair_then_turns_then_the_home_view() {
        let shot = View { eye: Vec3::new(0., 1., 5.), look: Vec3::new(0., 0.5, 0.), lens: 42. };
        let other = View { eye: Vec3::new(3., 1., 4.), ..shot };
        let (yes, no) = (|_: &[View]| true, |_: &[View]| false);
        assert_eq!(taken(&[shot], Some(&[other]), Vec3::ZERO, yes, no), Taken::Stands, "the file's own is not asked about walls");
        assert_eq!(taken(&[shot], Some(&[other]), Vec3::ZERO, no, |c| c[0].eye != shot.eye), Taken::Pair);
        assert_eq!(taken(&[shot], None, Vec3::ZERO, no, |c| c[0].eye.x.abs() > 1.), Taken::Turned(16.));
        assert_eq!(taken(&[shot], Some(&[other]), Vec3::ZERO, no, no), Taken::Home);
    }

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
        let roof = quad(Vec3::new(-8., 3., -8.), Vec3::new(8., 3., -8.), Vec3::new(8., 3., 8.), Vec3::new(-8., 3., 8.)).to_vec();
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
    fn a_clip_whose_frame_3_lies_inside_a_fir_is_not_shown() {
        let cast = [mon(1.6, 0.6), mon(-2.2, 0.7)];
        let frames: Vec<View> = (0..13).map(|i| View { eye: EYE + Vec3::X * 0.5 * i as f32, ..VIEW }).collect();
        let fir = Sight::new(block(Vec3::new(1.4, 0., 5.9), Vec3::new(1.6, 3., 6.1)), Vec3::ZERO);
        assert!(Sight::new(Vec::new(), Vec3::ZERO).shot(&frames, &cast, &[], 0.), "over an open field");
        assert!(!fir.shot(&frames, &cast, &[], 0.), "the eye goes into the fir between the frames that were sampled");
    }

    #[test]
    fn a_view_of_red_s_shoes_only_is_not_shown() {
        let red = [Stand { feet: Vec3::new(-0.9, 0., 3.), height: 1.6, radius: 0.3 }];
        let open = Sight::new(Vec::new(), Vec3::ZERO);
        assert!(open.shot(&[VIEW], &red, &red, 0.), "whole from the home view");
        let down = View { look: Vec3::new(0., 0., 4.), ..VIEW };
        assert!(!open.shot(&[down], &red, &red, 0.), "only his feet are in the picture");
    }

    const MIDDLE: Vec3 = Vec3::new(0., 0., -0.3);

    #[test]
    fn a_refused_clip_is_turned_by_the_smallest_turn_that_passes() {
        let cast = [mon(1.6, 0.6), mon(-2.2, 0.7)];
        let post = Sight::new(block(Vec3::new(-0.15, 0., 3.), Vec3::new(0.15, 3., 3.3)), Vec3::ZERO);
        let clip = vec![VIEW; 3];
        let (which, degrees) = post.choose(std::slice::from_ref(&clip), MIDDLE, &cast, &[], 0.).expect("turned far enough, it is clear");
        assert!(which == 0 && degrees != 0., "the post is before the clip as it stands: {degrees}");
        assert!(post.shot(&turned(&clip, MIDDLE, degrees), &cast, &[], 0.), "what is chosen passes");
        for k in 0..(degrees.abs() / TURN) as i32 {
            for side in [1., -1.] {
                assert!(!post.shot(&turned(&clip, MIDDLE, k as f32 * TURN * side), &cast, &[], 0.), "a smaller turn passed: {k}");
            }
        }
    }

    #[test]
    fn a_clip_no_turn_saves_gives_way_to_the_next_and_then_to_none() {
        let cast = [mon(1.6, 0.6), mon(-2.2, 0.7)];
        let at = |x: f32, z: f32, y: f32| Vec3::new(x, y, MIDDLE.z + z);
        let wall = |a: (f32, f32), b: (f32, f32)| quad(at(a.0, a.1, 0.), at(b.0, b.1, 0.), at(b.0, b.1, 3.), at(a.0, a.1, 3.));
        let ring = Sight::new([wall((-5., -5.), (5., -5.)), wall((5., -5.), (5., 5.)), wall((5., 5.), (-5., 5.)), wall((-5., 5.), (-5., -5.))].concat(), Vec3::ZERO);
        let far = vec![View { eye: Vec3::new(0., 1.5, 8.), ..VIEW }];
        let near = vec![View { eye: Vec3::new(0., 1.5, 3.3), look: Vec3::new(0., 0., -0.5), lens: 42. }];
        assert_eq!(ring.choose(&[far.clone(), near], MIDDLE, &cast, &[], 0.), Some((1, 0.)), "the far clip is outside the walls all round");
        assert_eq!(ring.choose(&[far], MIDDLE, &cast, &[], 0.), None, "no untested view");
    }

    /// A tuft as the maker draws it: an upright card across its cell's middle, 0.5 high.
    fn tuft(x: f32, z: f32) -> [[[f32; 3]; 3]; 2] {
        quad(Vec3::new(x - 0.5, 0., z), Vec3::new(x + 0.5, 0., z), Vec3::new(x + 0.5, 0.5, z), Vec3::new(x - 0.5, 0.5, z))
    }
    fn meadow(cells: &[(i32, i32)]) -> Sight {
        let mut sight = Sight::default();
        for (x, z) in cells {
            sight.add_grass(&tuft(*x as f32, *z as f32), Vec3::new(*x as f32, 0., *z as f32), Vec3::ZERO);
        }
        sight
    }

    #[test]
    fn grass_under_the_cast_is_cleared_and_shown_past() {
        let cast = [(-1., 3.), (0., 2.), (0., -2.), (1., -3.)].map(|(x, z)| Stand { feet: Vec3::new(x, 0., z), height: 0.7, radius: 0.3 });
        let under = cells_under(&cast);
        assert_eq!(under, [(-1, 3), (0, -2), (0, 2), (1, -3)]);
        let sight = meadow(&under);
        assert!(sight.shot(&[VIEW], &cast, &[], 0.), "over four grass cells, each cleared");
        assert!(sight.clear(VIEW, &cast, &[], 0.), "and to the old test");
        assert_eq!(sight.grass_on(&under).len(), 4, "the four pieces that are not drawn");
        assert_eq!(sight.grass_on(&[(5, 5)]), Vec::<Vec3>::new());
    }

    #[test]
    fn a_grass_cell_no_one_stands_on_is_solid_to_its_tuft_top() {
        let cast = [mon(-2.2, 0.4)];
        let low = View { eye: Vec3::new(0., 0.8, 3.), look: Vec3::new(0., 0., -2.), lens: 42. };
        assert!(!meadow(&[(0, -1)]).shot(&[low], &cast, &[], 0.), "the line to his head goes through the block");
        let patch = meadow(&[(1, 0)]);
        // (a line beside the card, along it: only the block is in its way)
        assert!(patch.crosses(Vec3::new(3., 0.3, 0.3), Vec3::new(-1., 0.3, 0.3)));
        assert!(!patch.crosses(Vec3::new(3., 0.6, 0.3), Vec3::new(-1., 0.6, 0.3)), "over the tuft top");
    }

    /// ground, then with a wall 3 m high at x = 6 from z -6 to 10.
    #[test]
    fn a_slide_behind_a_wall_is_not_played_and_those_before_it_are() {
        let slide = |from: Vec3, to: Vec3, yaw: f32, pitch: f32, lens: (f32, f32), frames: usize| -> Vec<View> {
            let (yaw, pitch) = (yaw.to_radians(), pitch.to_radians());
            let ahead = Vec3::new(yaw.sin() * pitch.cos(), -pitch.sin(), -yaw.cos() * pitch.cos());
            (0..frames).map(|i| {
                let k = i as f32 / (frames - 1) as f32;
                let eye = from.lerp(to, k);
                View { eye, look: eye + ahead, lens: lens.0 + (lens.1 - lens.0) * k }
            }).collect()
        };
        let default = slide(Vec3::new(0.96, 1.32, 8.84), Vec3::new(5.18, 1.33, 8.58), -11., 3.2, (20.6, 35.2), 331);
        let f102 = slide(Vec3::new(0.40, 0.58, 8.90), Vec3::new(2.86, 0.58, 8.33), -10., 2.2, (22., 22.), 180);
        let f101 = slide(Vec3::new(7.97, 0.39, 2.39), Vec3::new(7.97, 0.39, -1.63), -95., 4.0, (22., 40.), 300);
        let both = [mon(1.6, 0.4), mon(-2.2, 0.7)];
        let open = Sight::default();
        assert!(slides(&open, &default, &both) && slides(&open, &f102, &both), "open ground");
        let wall = Sight::new(block(Vec3::new(6., 0., -6.), Vec3::new(6.1, 3., 10.)), Vec3::ZERO);
        assert!(slides(&wall, &default, &both) && slides(&wall, &f102, &both), "the wall stands beside these two");
        assert!(!slides(&wall, &f101, &both), "behind the wall");
    }

    /// Step 6: the films' low clip (its eye 0.39 m over the ground) plays on flat ground and not where the ground rises 0.3 m under it.
    #[test]
    fn a_low_slide_plays_over_flat_ground_and_not_over_a_rise() {
        let eyes: Vec<View> = (0..300).map(|i| {
            let eye = Vec3::new(7.97, 0.39, 2.39 - 4.02 * i as f32 / 299.);
            View { eye, look: eye - Vec3::X, lens: 22. + 18. * i as f32 / 299. }
        }).collect();
        let both = [mon(1.6, 0.4), mon(-2.2, 0.7)];
        let flat = block(Vec3::new(-10., -0.2, -10.), Vec3::new(12., 0., 12.));
        assert!(slides(&Sight::new(flat.clone(), Vec3::ZERO), &eyes, &both), "flat ground");
        let mut risen = flat;
        risen.extend(block(Vec3::new(7.5, 0., -1.), Vec3::new(8.5, 0.3, 0.)));
        assert!(!slides(&Sight::new(risen, Vec3::ZERO), &eyes, &both), "a 0.3 m rise under its path");
    }

    /// Step 6: the game's own arc ends where a wall crosses it.
    #[test]
    fn the_arc_ends_before_a_wall() {
        let foe = [mon(-2.2, 0.7)];
        let eye = |degrees: f32| {
            let (s, c) = degrees.to_radians().sin_cos();
            Vec3::new(7. * s, 1.5, 7. * c - 1.)
        };
        // (a wall standing across the arc's sweep at 20 degrees, between the eye and the middle)
        let at = |degrees: f32| {
            let mid = eye(degrees).lerp(Vec3::new(0., 0.35, -2.2), 0.3);
            Sight::new(block(Vec3::new(mid.x - 0.05, 0., mid.z - 0.4), Vec3::new(mid.x + 0.05, 3., mid.z + 0.4)), Vec3::ZERO)
        };
        for (wall, most) in [(20., 18.), (4., 0.)] {
            let sight = at(wall);
            let far = firered_native_prototype::battle_camera::far_end(40., |d| sight.sees(eye(d), &foe, &[], &[], 0., &[]));
            assert!(far <= most, "a wall at {wall}: the arc ran to {far}");
        }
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

//! The battle happens where the player stands (BATTLE-scenery-that-lives BS-1, BS-2): outdoors the stage's own frame (its origin and the
//! turn of its row) is laid on the world, so the Pokemon, the people and the camera stand on the ground the player stood on and the
//! scenery of the battle is the loaded world. The stage's own places are written in a frame of their own (`battle_stage::Layout`: the
//! player's Pokemon at +Z, the foe's at -Z, the camera behind at +Z); a `Frame` says where that frame lies. The default frame is the far
//! stage (nothing of the world is near it); a place with no room for the row keeps it (BS-3).
//!
//! `find` is the strip finder of BS-2: from where RED stands and the way he faces (or the way the foe stands), the nearest turn of the
//! row, in steps, whose whole length (the camera's place behind RED to the foe's person) stands on walkable, level ground with no
//! solid scenery on it.
use bevy::prelude::*;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};

/// Where the far stage lies (the stage's own scenery, the versus shot's set): far from every map so the field never shows through.
pub(super) const STAGE: Vec3 = Vec3::new(4000., 0., 4000.);

/// A place of the stage's frame in the world: its origin and its turn about the vertical axis (radians; a positive turn carries the
/// row's far end, -Z, round towards -X).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Frame {
    pub origin: Vec3,
    pub yaw: f32,
}
impl Frame {
    /// The far stage: no turn.
    pub const STAGE: Frame = Frame { origin: STAGE, yaw: 0. };
    pub fn rot(self) -> Quat {
        Quat::from_rotation_y(self.yaw)
    }
    /// A point written in the frame (metres from its origin), in the world.
    pub fn world(self, local: Vec3) -> Vec3 {
        self.origin + self.rot() * local
    }
    /// A direction written in the frame, in the world.
    pub fn dir(self, local: Vec3) -> Vec3 {
        self.rot() * local
    }
    /// A point written in the far stage's own places (`STAGE + local`), in this frame.
    pub fn from_stage(self, p: Vec3) -> Vec3 {
        self.world(p - STAGE)
    }
    /// A point of the world, as the far stage's own places would write it.
    pub fn to_stage(self, p: Vec3) -> Vec3 {
        STAGE + self.rot().inverse() * (p - self.origin)
    }
    /// The turn that carries the row's far end (-Z) round to point along `way` (world x, z).
    pub fn yaw_towards(way: Vec2) -> f32 {
        (-way.x).atan2(-way.y)
    }
    /// The frame that stands RED's own place (`red_local`, in the frame) on `red` (his feet in the world) with the row turned by `yaw`.
    pub fn at_red(red: Vec3, red_local: Vec3, yaw: f32) -> Frame {
        let turn = Quat::from_rotation_y(yaw);
        let shift = turn * red_local;
        Frame { origin: Vec3::new(red.x - shift.x, red.y, red.z - shift.z), yaw }
    }
}

/// Whether this battle stands on the world (the far stage is then used for the versus shot only): the field's own RED and the foe's person
/// are not drawn, the stage has no scenery of its own.
/// How far each place of a battle on the world stands above (or below) the frame's origin: the ground under it (battlers 0 to 3, then
/// people 0 to 3), set when the frame is chosen; all zero on the far stage.
static LIFTS: [AtomicU32; 8] = [const { AtomicU32::new(0) }; 8];
pub(super) fn set_lifts(lifts: [f32; 8]) {
    for (b, v) in LIFTS.iter().zip(lifts) {
        b.store(v.to_bits(), Ordering::Relaxed);
    }
}
pub(super) fn lift(i: usize) -> f32 {
    if WORLD.load(Ordering::Relaxed) { f32::from_bits(LIFTS[i.min(7)].load(Ordering::Relaxed)) } else { 0. }
}

static WORLD_BATTLE: AtomicBool = AtomicBool::new(false);
pub(super) fn world_battle() -> bool {
    WORLD_BATTLE.load(Ordering::Relaxed)
}
pub(super) fn set_world_battle(on: bool) {
    WORLD_BATTLE.store(on, Ordering::Relaxed);
}

/// The frame now in use (bits of its origin and turn) and whether it is a world one; no world frame is the far stage.
static WORLD: AtomicBool = AtomicBool::new(false);
static BITS: [AtomicU32; 4] = [AtomicU32::new(0), AtomicU32::new(0), AtomicU32::new(0), AtomicU32::new(0)];

/// The frame the battle's places are in this frame.
pub(super) fn current() -> Frame {
    if !WORLD.load(Ordering::Relaxed) {
        return Frame::STAGE;
    }
    let f = |i: usize| f32::from_bits(BITS[i].load(Ordering::Relaxed));
    Frame { origin: Vec3::new(f(0), f(1), f(2)), yaw: f(3) }
}
/// Whether the battle's places are on the world (not on the far stage).
pub(super) fn in_world() -> bool {
    WORLD.load(Ordering::Relaxed)
}
/// Sets the frame in use: `Some` a world one, `None` the far stage.
pub(super) fn set(frame: Option<Frame>) {
    match frame {
        Some(f) => {
            for (b, v) in BITS.iter().zip([f.origin.x, f.origin.y, f.origin.z, f.yaw]) {
                b.store(v.to_bits(), Ordering::Relaxed);
            }
            WORLD.store(true, Ordering::Relaxed);
        }
        None => WORLD.store(false, Ordering::Relaxed),
    }
}

/// How far the row reaches from its origin: behind the camera's place (z = +MAIN_EYE.z) and past the foe's person (z = -4.7), with the
/// camera's drift and the people's bodies.
pub(super) const REACH_BACK: f32 = 6.4;
pub(super) const REACH_FRONT: f32 = -5.4;
/// How far to each side of the row's middle a single battle needs, and a double's (its pair stand 2 m apart; the camera's side views
/// stand off to the side of the row).
pub(super) const HALF_WIDTH: f32 = 1.4;
pub(super) const HALF_WIDTH_DOUBLE: f32 = 2.8;
/// The most the ground may rise or fall over the row, in metres: the Pokemon stand on the origin's level.
pub(super) const LEVEL: f32 = 0.35;
/// The most it may when no row is that level (a slope of a route: the row on its gentlest turn, the Pokemon a little above or below it).
pub(super) const LEVEL_SLOPE: f32 = 0.5;
/// A last turn for a narrow shelf of a route (a terrace of three cells, Route 4): a row of half the width on ground that steps up to
/// a metre; the places stand each on the ground under them (`lift`), so a step does not bury or lift a Pokemon.
pub(super) const LEVEL_STEP: f32 = 1.0;
pub(super) const HALF_WIDTH_NARROW: f32 = 1.0;
pub(super) const HALF_WIDTH_DOUBLE_NARROW: f32 = 2.2;
/// Where the main camera's lens stands in the row's own frame (x, z; its height is the camera's own): a single battle's, and a double's.
pub(super) const LENS: Vec2 = Vec2::new(0.9, 5.6);
pub(super) const LENS_DOUBLE: Vec2 = Vec2::new(0., 5.6);
/// How near the lens the ground must be level, in metres, and how far it may step from the ground under the lens (a bank beside the
/// camera shows as a wall across the picture's corner, and no scenery rule can take a bank's own wall away).
pub(super) const LENS_RADIUS: f32 = 4.;
pub(super) const LENS_STEP: f32 = 0.5;
/// What a row whose lens stands by a bank costs more, in steps of turn: a clear row up to this much dearer is chosen, else the bank is borne.
const LENS_PENALTY: f32 = 5.;
/// The steps the row is turned in, in degrees, tried from the wanted way outwards, both sides.
const TURN_STEP: f32 = 15.;

/// What the finder asks of the place: the world as the game draws it, in map cells (a cell's middle is at its own x, z).
pub(super) struct Ground<'a> {
    /// A cell a person can stand on (FireRed's own collision; water and ledges are not).
    pub walkable: &'a dyn Fn(i32, i32) -> bool,
    /// Solid scenery at this point (a tree, a building, a rock the area's models draw), whatever the collision says.
    pub solid: &'a dyn Fn(f32, f32) -> bool,
    /// The ground's height at this point.
    pub height: &'a dyn Fn(f32, f32) -> f32,
}

/// Whether the row laid by `frame` stands whole on `ground`.
pub(super) fn fits(frame: Frame, double: bool, ground: &Ground, level: f32, narrow: bool) -> bool {
    let half = match (double, narrow) {
        (false, false) => HALF_WIDTH,
        (true, false) => HALF_WIDTH_DOUBLE,
        (false, true) => HALF_WIDTH_NARROW,
        (true, true) => HALF_WIDTH_DOUBLE_NARROW,
    };
    let mut z = REACH_FRONT;
    while z <= REACH_BACK + 1e-3 {
        let mut x = -half;
        while x <= half + 1e-3 {
            let p = frame.world(Vec3::new(x, 0., z));
            if !(ground.walkable)(p.x.round() as i32, p.z.round() as i32) || (ground.solid)(p.x, p.z) || ((ground.height)(p.x, p.z) - frame.origin.y).abs() > level {
                return false;
            }
            x += 0.5;
        }
        z += 0.5;
    }
    true
}

/// Whether the ground within `LENS_RADIUS` of the lens of the row laid by `frame` stays within `LENS_STEP` of the ground under the lens.
pub(super) fn lens_clear(frame: Frame, double: bool, ground: &Ground) -> bool {
    let lens = if double { LENS_DOUBLE } else { LENS };
    let at = frame.world(Vec3::new(lens.x, 0., lens.y));
    let here = (ground.height)(at.x, at.z);
    let mut dz = -LENS_RADIUS;
    while dz <= LENS_RADIUS + 1e-3 {
        let mut dx = -LENS_RADIUS;
        while dx <= LENS_RADIUS + 1e-3 {
            if dx * dx + dz * dz <= LENS_RADIUS * LENS_RADIUS && ((ground.height)(at.x + dx, at.z + dz) - here).abs() > LENS_STEP {
                return false;
            }
            dx += 1.;
        }
        dz += 1.;
    }
    true
}

/// How far the row may slide along its own length from where RED stands, in metres, and what a metre of it costs against a step of turn:
/// RED's own place is what the world shows, so a slide is the dearer of the two.
const SLIDE_MAX: f32 = 5.;
const SLIDE_COST: f32 = 0.7;

/// The strip finder (BS-2): RED stands at `red` (feet, in the world) at `red_local` of the frame; the row should run along `way` (world
/// x, z: the way he faces, or the way the foe's person stands). Among the turns of the row (steps of `TURN_STEP`, both sides) and
/// the slides along it (a metre at a time, up to `SLIDE_MAX`), the cheapest that fits (a turn costs a step each, a slide `SLIDE_COST` a
/// metre; none and none costs nothing); None when none fits (the far stage is used, BS-3).
pub(super) fn find(red: Vec3, red_local: Vec3, way: Vec2, double: bool, ground: &Ground) -> Option<Frame> {
    let wanted = Frame::yaw_towards(if way.length_squared() > 1e-6 { way.normalize() } else { Vec2::new(0., -1.) });
    let steps = (360. / TURN_STEP) as i32;
    let mut options: Vec<(f32, i32, i32)> = Vec::new();
    for k in -(steps / 2)..=(steps / 2) {
        if k == -(steps / 2) {
            continue;
        }
        for slide in -(SLIDE_MAX as i32)..=(SLIDE_MAX as i32) {
            options.push((k.abs() as f32 + slide.abs() as f32 * SLIDE_COST, k, slide));
        }
    }
    options.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.abs().cmp(&b.1.abs())).then(a.2.abs().cmp(&b.2.abs())));
    [(LEVEL, false), (LEVEL_SLOPE, false), (LEVEL_STEP, true)].into_iter().find_map(|(level, narrow)| {
        // The cheapest row of this tier that fits, a row whose lens stands by a bank counting `LENS_PENALTY` dearer (the options run
        // from the cheapest up, so the scan ends where no option can beat the best so far; a tie keeps the first).
        let mut best: Option<(f32, Frame)> = None;
        for &(cost, k, slide) in &options {
            if best.is_some_and(|(score, _)| cost >= score) {
                break;
            }
            let yaw = wanted + (k as f32 * TURN_STEP).to_radians();
            // RED's place slides along the row (towards the foe when positive): the frame is laid so he stands where he is, then its origin
            // moves by the slide, so the row (and its camera) lies elsewhere and he is moved to his own place on it.
            let base = Frame::at_red(red, red_local, yaw);
            let along = Quat::from_rotation_y(yaw) * Vec3::NEG_Z;
            let frame = Frame { origin: base.origin + along * slide as f32, yaw };
            if !fits(frame, double, ground, level, narrow) {
                continue;
            }
            let score = cost + if lens_clear(frame, double, ground) { 0. } else { LENS_PENALTY };
            if best.is_none_or(|(s, _)| score < s) {
                best = Some((score, frame));
            }
        }
        best.map(|(_, frame)| frame)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn open<'a>(walkable: &'a dyn Fn(i32, i32) -> bool, solid: &'a dyn Fn(f32, f32) -> bool, height: &'a dyn Fn(f32, f32) -> f32) -> Ground<'a> {
        Ground { walkable, solid, height }
    }

    #[test]
    fn a_frames_points_go_out_and_come_back() {
        let f = Frame { origin: Vec3::new(10., 2., 7.), yaw: 0.9 };
        let p = Vec3::new(1.5, 0.3, -2.);
        assert!((f.to_stage(f.from_stage(STAGE + p)) - (STAGE + p)).length() < 1e-4);
        // The row's far end (-Z) points the way the yaw was asked for.
        let way = Vec2::new(1., 0.);
        let g = Frame { origin: Vec3::ZERO, yaw: Frame::yaw_towards(way) };
        let far = g.dir(Vec3::NEG_Z);
        assert!((far.x - 1.).abs() < 1e-5 && far.z.abs() < 1e-5, "{far:?}");
    }

    #[test]
    fn the_row_stands_on_red_and_runs_the_way_asked() {
        let red = Vec3::new(16., 0., 9.);
        let local = Vec3::new(-0.3, 0., 3.9);
        let open_ground = open(&|_, _| true, &|_, _| false, &|_, _| 0.);
        let f = find(red, local, Vec2::new(1., 0.), false, &open_ground).unwrap();
        let at = f.world(local);
        assert!((at - red).length() < 1e-4, "RED stands on his own place when nothing is in the way: {at:?}");
        let foe = f.world(Vec3::new(0., 0., -2.2));
        assert!(foe.x > red.x + 4. && (foe.z - red.z).abs() < 0.7, "the foe's Pokemon stands ahead of him: {foe:?}");
    }

    #[test]
    fn a_wall_ahead_slides_the_row_back_before_it_turns_it() {
        // RED faces east with a wall 6 m ahead: the row (about 9 m ahead of him) fits when it slides back, still facing east.
        let red = Vec3::new(16., 0., 9.);
        let local = Vec3::new(-0.3, 0., 3.9);
        let wall = |x: f32, _z: f32| x > 22.;
        let g = open(&|_, _| true, &wall, &|_, _| 0.);
        let f = find(red, local, Vec2::new(1., 0.), false, &g).unwrap();
        assert!((f.yaw - Frame::yaw_towards(Vec2::new(1., 0.))).abs() < 1e-5, "still facing east");
        assert!(f.world(local).x < red.x - 1.9, "slid back: {:?}", f.world(local));
    }

    #[test]
    fn a_blocked_way_turns_the_row_and_a_closed_place_gives_none() {
        let red = Vec3::new(16., 0., 9.);
        let local = Vec3::new(-0.3, 0., 3.9);
        // Solid scenery all round to the east, from 3 m on, as far as the row can slide: the row turns to the nearest free way.
        let wall = |x: f32, _z: f32| x > 19. && x < 60.;
        let g = open(&|_, _| true, &wall, &|_, _| 0.);
        let f = find(red, local, Vec2::new(1., 0.), false, &g).unwrap();
        assert!(f.yaw != Frame::yaw_towards(Vec2::new(1., 0.)));
        assert!(fits(f, false, &g, LEVEL, false));
        // Only RED's own cell stands free: no turn fits.
        let cell = |x: i32, z: i32| (x, z) == (16, 9);
        assert!(find(red, local, Vec2::new(1., 0.), false, &open(&cell, &|_, _| false, &|_, _| 0.)).is_none());
        // Ground that rises away from him on every side does not fit either.
        let hill = |x: f32, z: f32| ((x - 16.).abs() + (z - 9.).abs()).min(3.) * 0.5;
        assert!(find(red, local, Vec2::new(1., 0.), false, &open(&|_, _| true, &|_, _| false, &hill)).is_none());
    }

    #[test]
    fn the_lens_clear_test_reads_the_ground_heights_round_the_lens() {
        let frame = Frame { origin: Vec3::new(30., 0., 30.), yaw: 0.4 };
        let lens = frame.world(Vec3::new(LENS.x, 0., LENS.y));
        let flat = open(&|_, _| true, &|_, _| false, &|_, _| 0.);
        assert!(lens_clear(frame, false, &flat), "flat ground is clear");
        // A bank a metre high that begins 3 m east of the lens stands inside the radius: not clear. Beginning 5 m east, it is outside: clear.
        let near_bank = move |x: f32, _z: f32| if x > lens.x + 3. { 1. } else { 0. };
        assert!(!lens_clear(frame, false, &open(&|_, _| true, &|_, _| false, &near_bank)));
        let far_bank = move |x: f32, _z: f32| if x > lens.x + 5. { 1. } else { 0. };
        assert!(lens_clear(frame, false, &open(&|_, _| true, &|_, _| false, &far_bank)));
        // A step of a third of a metre is borne (below LENS_STEP).
        let low = move |x: f32, _z: f32| if x > lens.x + 3. { 0.3 } else { 0. };
        assert!(lens_clear(frame, false, &open(&|_, _| true, &|_, _| false, &low)));
    }

    #[test]
    fn a_row_whose_camera_stands_by_a_bank_slides_to_one_that_stands_clear() {
        let red = Vec3::new(16., 0., 9.);
        let local = Vec3::new(-0.3, 0., 3.9);
        let way = Vec2::new(1., 0.);
        let flat = open(&|_, _| true, &|_, _| false, &|_, _| 0.);
        let plain = find(red, local, way, false, &flat).unwrap();
        let lens = plain.world(Vec3::new(LENS.x, 0., LENS.y));
        // A bank a metre high begins 2.5 m behind the plain row's lens (behind the row's own reach, so the plain row still fits).
        let back = plain.dir(Vec3::Z);
        let back = Vec2::new(back.x, back.z);
        let bank = move |x: f32, z: f32| if Vec2::new(x - lens.x, z - lens.z).dot(back) > 2.5 { 1. } else { 0. };
        let g = open(&|_, _| true, &|_, _| false, &bank);
        assert!(fits(plain, false, &g, LEVEL, false) && !lens_clear(plain, false, &g), "the plain row fits but its lens stands by the bank");
        let f = find(red, local, way, false, &g).unwrap();
        assert!(lens_clear(f, false, &g), "the row chosen stands clear of the bank: {f:?}");
        assert!(fits(f, false, &g, LEVEL, false) && f != plain);
    }
}

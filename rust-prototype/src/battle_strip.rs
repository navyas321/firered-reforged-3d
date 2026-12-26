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
    /// How the row's places are drawn together along the ground (1 the stage's own spacing; less where the world has no room for it: the people
    /// and Pokemon stand closer, as in Let's Go's indoor battles). Heights are not scaled.
    pub scale: f32,
}
impl Frame {
    /// The far stage: no turn.
    pub const STAGE: Frame = Frame { origin: STAGE, yaw: 0., scale: 1. };
    pub fn rot(self) -> Quat {
        Quat::from_rotation_y(self.yaw)
    }
    /// A point written in the frame (metres from its origin), in the world.
    pub fn world(self, local: Vec3) -> Vec3 {
        self.origin + self.rot() * Vec3::new(local.x * self.scale, local.y, local.z * self.scale)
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
        let q = self.rot().inverse() * (p - self.origin);
        STAGE + Vec3::new(q.x / self.scale, q.y, q.z / self.scale)
    }
    /// The turn that carries the row's far end (-Z) round to point along `way` (world x, z).
    pub fn yaw_towards(way: Vec2) -> f32 {
        (-way.x).atan2(-way.y)
    }
    /// The frame that stands RED's own place (`red_local`, in the frame) on `red` (his feet in the world) with the row turned by `yaw`.
    pub fn at_red(red: Vec3, red_local: Vec3, yaw: f32) -> Frame {
        Frame::at_red_scaled(red, red_local, yaw, 1.)
    }
    /// The same with the row's places drawn together by `scale`.
    pub fn at_red_scaled(red: Vec3, red_local: Vec3, yaw: f32, scale: f32) -> Frame {
        let turn = Quat::from_rotation_y(yaw);
        let shift = turn * Vec3::new(red_local.x * scale, red_local.y, red_local.z * scale);
        Frame { origin: Vec3::new(red.x - shift.x, red.y, red.z - shift.z), yaw, scale }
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

/// Where the home view's eye stands in the frame's own places when the search moved it (`battle_stage::outdoor_row`); unset: the
/// wide view's own place.
static HOME: [AtomicU32; 3] = [const { AtomicU32::new(0) }; 3];
static HOME_SET: AtomicBool = AtomicBool::new(false);
pub(super) fn set_home(eye: Option<Vec3>) {
    for (b, v) in HOME.iter().zip(eye.unwrap_or(Vec3::ZERO).to_array()) {
        b.store(v.to_bits(), Ordering::Relaxed);
    }
    HOME_SET.store(eye.is_some(), Ordering::Relaxed);
}
pub(super) fn home_eye() -> Option<Vec3> {
    HOME_SET.load(Ordering::Relaxed).then(|| Vec3::from_array(std::array::from_fn(|i| f32::from_bits(HOME[i].load(Ordering::Relaxed)))))
}

/// How far each place (battlers 0 to 3, then people 0 to 3) steps sideways in the frame off a lip, water or a face
/// (`battle_stage::outdoor_row`); zero elsewhere.
static ASIDE: [AtomicU32; 8] = [const { AtomicU32::new(0) }; 8];
pub(super) fn set_aside(aside: [f32; 8]) {
    for (b, v) in ASIDE.iter().zip(aside) {
        b.store(v.to_bits(), Ordering::Relaxed);
    }
}
pub(super) fn aside(i: usize) -> f32 {
    f32::from_bits(ASIDE[i.min(7)].load(Ordering::Relaxed))
}

/// How much free ground lies behind the foe, in metres, up to the wall or furniture behind it: the backdrop's veil stands no farther
/// (a wall nearer than the veil stayed light). Set with the lifts.
static BACK_ROOM: AtomicU32 = AtomicU32::new(0x7f7f_ffff);
pub(super) fn set_back_room(metres: f32) {
    BACK_ROOM.store(metres.to_bits(), Ordering::Relaxed);
}
pub(super) fn back_room() -> f32 {
    if WORLD.load(Ordering::Relaxed) { f32::from_bits(BACK_ROOM.load(Ordering::Relaxed)) } else { f32::MAX }
}

/// The free ground behind the place `from` of the row laid by `frame` (away from the camera), in metres; no limit past 4 of the row's.
pub(super) fn free_behind(frame: Frame, from: Vec3, ground: &Ground) -> f32 {
    let mut d = 0.;
    while d < 4. {
        let p = frame.world(from + Vec3::new(0., 0., -(d + 0.25)));
        if !(ground.walkable)(p.x.round() as i32, p.z.round() as i32) || (ground.solid)(p.x, p.z) {
            return d * frame.scale;
        }
        d += 0.25;
    }
    f32::MAX
}

/// How far the idle arc may go on this ground (BC-8), in degrees, set when the frame is chosen (like the lifts); no limit on the far stage.
static ARC_ROOM: AtomicU32 = AtomicU32::new(0);
pub(super) fn set_arc_room(degrees: f32) {
    ARC_ROOM.store(degrees.to_bits(), Ordering::Relaxed);
}
pub(super) fn arc_room() -> f32 {
    if WORLD.load(Ordering::Relaxed) { f32::from_bits(ARC_ROOM.load(Ordering::Relaxed)) } else { f32::MAX }
}

/// How far the camera's arc may go on the ground `g` (BC-8): the last 2 degree sample, from home on, whose eye (`eye_at(degrees)`, a point of
/// the world) has, at every 0.5 m of the line from under it to the stage's middle `aim`, ground that is not solid scenery and lies at least
/// half a metre under the eye. The first sample that fails ends the arc.
pub(super) fn arc_room_of(eye_at: &dyn Fn(f32) -> Vec3, aim: Vec3, range: f32, g: &Ground) -> f32 {
    firered_native_prototype::battle_camera::far_end(range, |degrees| {
        let eye = eye_at(degrees);
        let steps = (Vec2::new(aim.x - eye.x, aim.z - eye.z).length() / 0.5).ceil().max(1.) as usize;
        (0..=steps).all(|i| {
            let p = eye.lerp(aim, i as f32 / steps as f32);
            !(g.solid)(p.x, p.z) && (g.height)(p.x, p.z) <= eye.y - 0.5
        })
    })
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
static BITS: [AtomicU32; 5] = [AtomicU32::new(0), AtomicU32::new(0), AtomicU32::new(0), AtomicU32::new(0), AtomicU32::new(0x3f80_0000)];

/// The frame the battle's places are in this frame.
pub(super) fn current() -> Frame {
    if !WORLD.load(Ordering::Relaxed) {
        return Frame::STAGE;
    }
    let f = |i: usize| f32::from_bits(BITS[i].load(Ordering::Relaxed));
    Frame { origin: Vec3::new(f(0), f(1), f(2)), yaw: f(3), scale: f(4) }
}
/// Whether the battle's places are on the world (not on the far stage).
pub(super) fn in_world() -> bool {
    WORLD.load(Ordering::Relaxed)
}
/// Sets the frame in use: `Some` a world one, `None` the far stage.
pub(super) fn set(frame: Option<Frame>) {
    match frame {
        Some(f) => {
            for (b, v) in BITS.iter().zip([f.origin.x, f.origin.y, f.origin.z, f.yaw, f.scale]) {
                b.store(v.to_bits(), Ordering::Relaxed);
            }
            WORLD.store(true, Ordering::Relaxed);
        }
        None => WORLD.store(false, Ordering::Relaxed),
    }
}

/// How far the row reaches from its origin: behind the camera's place (z = +MAIN_EYE.z) and past the foe's person (z = -6.5 at most), with the
/// camera's drift and the people's bodies.
pub(super) const REACH_BACK: f32 = 6.4;
pub(super) const REACH_FRONT: f32 = -7.0;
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
/// How far past the row's own reach a Pokemon of the field still counts as standing in the picture (it fades away rather than stand in it).
const STRIP_MARGIN: f32 = 1.0;
/// Whether a point of the world stands inside the picture of a battle on the world: the row's reach, front and back, and its width (a double's
/// is wider), with a margin.
pub(super) fn in_strip(frame: Frame, at: Vec3, double: bool) -> bool {
    let local = frame.rot().inverse() * (at - frame.origin);
    let half = if double { HALF_WIDTH_DOUBLE } else { HALF_WIDTH } + STRIP_MARGIN;
    local.x.abs() <= half && local.z >= REACH_FRONT - STRIP_MARGIN && local.z <= REACH_BACK + STRIP_MARGIN
}

/// The steps the row is turned in, in degrees, tried from the wanted way outwards, both sides.
const TURN_STEP: f32 = 15.;
/// The most the row may turn from the wanted way (the way he faces or the line to the trainer's own place), in steps of `TURN_STEP`: under a quarter
/// turn, so the foe's side always faces the way the foe stands and the row is never flipped behind RED (owner, 0.17.2; CI: JANICE stands east and the
/// foe's Pokemon stood west). The squeezed and forced turns follow the same rule.
const MAX_TURN_STEPS: i32 = 5;

/// What the finder asks of the place: the world as the game draws it, in map cells (a cell's middle is at its own x, z).
pub(super) struct Ground<'a> {
    /// A cell a person can stand on (FireRed's own collision; water and ledges are not).
    pub walkable: &'a dyn Fn(i32, i32) -> bool,
    /// Solid scenery at this point (a tree, a building, a rock the area's models draw), whatever the collision says.
    pub solid: &'a dyn Fn(f32, f32) -> bool,
    /// The ground's height at this point.
    pub height: &'a dyn Fn(f32, f32) -> f32,
}

/// One try of the finder, from the roomiest to the barest: how much the ground may differ in height, how far to each side of the row's middle
/// it must be free (a single battle's, a double's) and how far past the foe's Pokemon it must reach. A path of a forest, a cave's passage or
/// a tower's aisle is narrower than a route's field: its battle takes a thinner and a shorter row of its own ground before it takes the far set.
#[derive(Clone, Copy, Debug)]
pub(super) struct Pass {
    pub level: f32,
    pub half: [f32; 2],
    pub front: f32,
}
/// The foe's Pokemon stands at z = -3.8 and its person at -6.1; the shortest row still holds the Pokemon and a metre round it.
pub(super) const REACH_FRONT_SHORT: f32 = -4.8;
/// The thinnest row holds the two places of a double (x = 1 m each side) and a Pokemon's width.
pub(super) const HALF_WIDTH_THIN: f32 = 0.5;
pub(super) const HALF_WIDTH_DOUBLE_THIN: f32 = 1.3;
pub(super) const PASSES: [Pass; 6] = [
    Pass { level: LEVEL, half: [HALF_WIDTH, HALF_WIDTH_DOUBLE], front: REACH_FRONT },
    Pass { level: LEVEL_SLOPE, half: [HALF_WIDTH, HALF_WIDTH_DOUBLE], front: REACH_FRONT },
    Pass { level: LEVEL_STEP, half: [HALF_WIDTH_NARROW, HALF_WIDTH_DOUBLE_NARROW], front: REACH_FRONT },
    Pass { level: LEVEL_STEP, half: [HALF_WIDTH_THIN, HALF_WIDTH_DOUBLE_THIN], front: REACH_FRONT },
    Pass { level: LEVEL_STEP, half: [HALF_WIDTH_NARROW, HALF_WIDTH_DOUBLE_NARROW], front: REACH_FRONT_SHORT },
    Pass { level: LEVEL_STEP, half: [HALF_WIDTH_THIN, HALF_WIDTH_DOUBLE_THIN], front: REACH_FRONT_SHORT },
];

/// Battles at sea (step 3): the highest a rock under the water's face may stand out of it for a row to be laid over its cell.
pub(super) const SEA_ROCK_M: f32 = 0.2;
/// The water finder: a cell is open water for a row when it is water on RED's level (`water`) and nothing stands more than SEA_ROCK_M
/// over the `surface` at its middle (`near`: whether a face of anything comes within that far of a point).
pub(super) fn open_water(x: i32, z: i32, surface: f32, water: &dyn Fn(i32, i32) -> bool, near: &dyn Fn(Vec3, f32) -> bool) -> bool {
    const REACH: f32 = 0.15;
    water(x, z) && !near(Vec3::new(x as f32, surface + SEA_ROCK_M + REACH, z as f32), REACH)
}

/// Whether the row laid by `frame` stands whole on `ground`.
pub(super) fn fits(frame: Frame, double: bool, ground: &Ground, level: f32, narrow: bool) -> bool {
    let half = match narrow {
        false => [HALF_WIDTH, HALF_WIDTH_DOUBLE],
        true => [HALF_WIDTH_NARROW, HALF_WIDTH_DOUBLE_NARROW],
    };
    fits_pass(frame, double, ground, &Pass { level, half, front: REACH_FRONT })
}

/// Whether the row laid by `frame` stands whole on `ground`, as `pass` asks.
pub(super) fn fits_pass(frame: Frame, double: bool, ground: &Ground, pass: &Pass) -> bool {
    let (half, level) = (pass.half[usize::from(double)], pass.level);
    let mut z = pass.front;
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
    // A double's RED stands beside the pair, outside the row's half width (BC-30): his own spot, with his reach, is ground of the row too.
    if double {
        let red = super::battle_stage::Layout::red_local(true);
        let r = super::battle_stage::PERSON_RADIUS;
        for (dx, dz) in [(0., 0.), (-r, 0.), (r, 0.), (0., -r), (0., r)] {
            let p = frame.world(red + Vec3::new(dx, 0., dz));
            if !(ground.walkable)(p.x.round() as i32, p.z.round() as i32) || (ground.solid)(p.x, p.z) || ((ground.height)(p.x, p.z) - frame.origin.y).abs() > level {
                return false;
            }
        }
    }
    true
}

/// How far the row may slide along its own length from where RED stands, in metres, and what a metre of it costs against a step of turn:
/// RED's own place is what the world shows, so a slide is the dearer of the two.
const SLIDE_MAX: f32 = 5.;
const SLIDE_COST: f32 = 0.7;

/// Every turn (steps of `TURN_STEP`, both sides) the finders try, nearest the wanted way first: (cost, turn steps, slide metres). A slide would
/// move RED (his drawn place is a place of the row), which a battle must never do (owner, 0.17.1: "Red teleports a lot before battles"), so
/// the slide is always 0: RED stands where he stands and only the row turns about him.
fn turn_options() -> Vec<(f32, i32, i32)> {
    let steps = (360. / TURN_STEP) as i32;
    let mut options: Vec<(f32, i32, i32)> = Vec::new();
    for k in -(steps / 2)..=(steps / 2) {
        if k.abs() > MAX_TURN_STEPS {
            continue;
        }
        options.push((k.abs() as f32, k, 0));
    }
    options.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.abs().cmp(&b.1.abs())).then(a.2.abs().cmp(&b.2.abs())));
    options
}

/// The strip finder (BS-2): RED stands at `red` (feet, in the world) at `red_local` of the frame; the row should run along `way` (world
/// x, z: the way he faces, or the way the foe's person stands). Among the turns of the row (steps of `TURN_STEP`, both sides) and
/// the slides along it (a metre at a time, up to `SLIDE_MAX`), the cheapest that fits (a turn costs a step each, a slide `SLIDE_COST` a
/// metre; none and none costs nothing); None when none fits (the far stage is used, BS-3). A row whose camera foreground is clear comes
/// first (`clear_first`).
pub(super) fn find(red: Vec3, red_local: Vec3, way: Vec2, double: bool, ground: &Ground, accept: &dyn Fn(Frame) -> bool) -> Option<Frame> {
    let wanted = Frame::yaw_towards(if way.length_squared() > 1e-6 { way.normalize() } else { Vec2::new(0., -1.) });
    let options = turn_options();
    clear_first(|foreground| PASSES.iter().find_map(|pass| options.iter().find_map(|&(_, k, slide)| {
        let yaw = wanted + (k as f32 * TURN_STEP).to_radians();
        // RED's place slides along the row (towards the foe when positive): the frame is laid so he stands where he is, then its origin
        // moves by the slide, so the row (and its camera) lies elsewhere and he is moved to his own place on it.
        let base = Frame::at_red(red, red_local, yaw);
        let along = Quat::from_rotation_y(yaw) * Vec3::NEG_Z;
        let frame = Frame { origin: base.origin + along * slide as f32, yaw, scale: 1. };
        (fits_pass(frame, double, ground, pass) && (!foreground || foreground_clear(frame, ground)) && accept(frame)).then_some(frame)
    })))
}

/// The one rule of every finder's choice (BUG-96f02404, 0.18.0 #442): a row whose camera foreground is clear (no ledge step or solid block in the
/// lower corners of the picture, `foreground_clear`) is the first choice over all the finder's tries; only when none is, the row it takes as before.
/// `pick(true)` is the finder asking for a clear foreground, `pick(false)` without.
fn clear_first(pick: impl Fn(bool) -> Option<Frame>) -> Option<Frame> {
    pick(true).or_else(|| pick(false))
}

/// The most the ground may step from the row's own level in the camera's foreground, in metres (a ledge's step is about a metre).
pub(super) const FOREGROUND_STEP: f32 = 0.6;

/// Whether the camera's foreground of the row laid by `frame` is clear (0.18.0, "Battles in the world": a ledge or a log in the lower right of
/// the picture): to each side of the row, from the foe's side of the camera back past it, the ground is within `FOREGROUND_STEP` of the row's
/// level and no solid scenery stands on the cells nearest the camera.
pub(super) fn foreground_clear(frame: Frame, ground: &Ground) -> bool {
    let mut z = 1.5;
    while z <= REACH_BACK + 1.5 + 1e-3 {
        let mut x = -4.0;
        while x <= 4.0 + 1e-3 {
            let p = frame.world(Vec3::new(x, 0., z));
            let near = x.abs() <= 2.5 && z >= 3.;
            if ((ground.height)(p.x, p.z) - frame.origin.y).abs() > FOREGROUND_STEP || (near && (ground.solid)(p.x, p.z)) {
                return false;
            }
            x += 0.5;
        }
        z += 0.5;
    }
    true
}

/// What a battle needs of the world when no whole row fits (C38, "battles possible pretty much anywhere"): only the places something stands
/// on need ground. `points` are the places of RED, his Pokemon and the foe's Pokemon (frame coordinates); each cell must be walkable, clear of
/// solid scenery and within `LEVEL_STEP` of the origin's height (each is lifted to the surface under it, `lift`). `free` are places that need
/// only be clear of solid scenery (the foe's person in a trainer battle, who stands where his own script put him). The line from RED to the
/// foe (his person, or in a wild battle the Pokemon) must be clear of solid scenery; the camera behind needs nothing (the boom shortens, `clear_view`).
pub(super) struct Standing<'a> {
    pub points: &'a [Vec3],
    pub free: &'a [Vec3],
    /// How far along the row (the frame's z) the line from RED has to be clear: the foe's person in a trainer battle, else the foe's Pokemon.
    pub line_end: f32,
    /// The trainer's own cell (the world's x, z), where a trainer battle's foe person may stand whatever the ground; everywhere else he too needs walkable ground.
    pub trainer_at: Option<Vec2>,
}

/// Whether the places of `st`, laid by `frame`, stand on `ground`; the first that does not, as a reason.
fn standing_breaks(frame: Frame, ground: &Ground, st: &Standing) -> Option<String> {
    for p in st.points {
        let w = frame.world(*p);
        if !(ground.walkable)(w.x.round() as i32, w.z.round() as i32) {
            return Some(format!("the place at {:.1},{:.1} is not walkable", w.x, w.z));
        }
        if (ground.solid)(w.x, w.z) {
            return Some(format!("the place at {:.1},{:.1} is under solid scenery", w.x, w.z));
        }
        if ((ground.height)(w.x, w.z) - frame.origin.y).abs() > LEVEL_STEP {
            return Some(format!("the place at {:.1},{:.1} is more than a metre from the player's level", w.x, w.z));
        }
    }
    for p in st.free {
        let w = frame.world(*p);
        // The foe's person stands on his own cell, or on walkable ground: never on water, a ledge face or the void.
        if !st.trainer_at.is_some_and(|t| (t - Vec2::new(w.x, w.z)).length() < TRAINER_CELL) {
            if !(ground.walkable)(w.x.round() as i32, w.z.round() as i32) {
                return Some(format!("the foe's person at {:.1},{:.1} is not walkable", w.x, w.z));
            }
            if (ground.solid)(w.x, w.z) {
                return Some(format!("the foe's person at {:.1},{:.1} is under solid scenery", w.x, w.z));
            }
        }
    }
    // The line between RED and the foe's person (the middle of the row): nothing solid on it.
    let (from, to) = (REACH_RED_Z, st.line_end);
    let mut z = from;
    while z >= to {
        let w = frame.world(Vec3::new(0., 0., z));
        if (ground.solid)(w.x, w.z) {
            return Some(format!("solid scenery stands on the line between them at {:.1},{:.1}", w.x, w.z));
        }
        z -= 0.5;
    }
    None
}
/// How near the trainer's own cell the foe's person counts as standing on it, in metres.
const TRAINER_CELL: f32 = 0.75;
/// RED's place along the row (z in the frame's metres): where the line between the two starts.
const REACH_RED_Z: f32 = 3.9;

/// The finder of last resort before the far set: the turn and slide nearest the wanted way on which only the standing places need ground.
pub(super) fn find_standing(red: Vec3, red_local: Vec3, way: Vec2, ground: &Ground, st: &Standing) -> Option<Frame> {
    let wanted = Frame::yaw_towards(if way.length_squared() > 1e-6 { way.normalize() } else { Vec2::new(0., -1.) });
    clear_first(|foreground| turn_options().iter().find_map(|&(_, k, slide)| {
        let yaw = wanted + (k as f32 * TURN_STEP).to_radians();
        let base = Frame::at_red(red, red_local, yaw);
        let along = Quat::from_rotation_y(yaw) * Vec3::NEG_Z;
        let frame = Frame { origin: base.origin + along * slide as f32, yaw, scale: 1. };
        (standing_breaks(frame, ground, st).is_none() && (!foreground || foreground_clear(frame, ground))).then_some(frame)
    }))
}

/// How much the row's places may be drawn together, from the stage's own spacing down (Let's Go's indoor battles stand close).
pub(super) const SQUEEZES: [f32; 5] = [1., 0.85, 0.7, 0.55, 0.4];

/// The roomiest spacing and the nearest turn at which every standing place is on ground, RED where he stands: like `find_standing` over the squeezes.
pub(super) fn find_squeezed(red: Vec3, red_local: Vec3, way: Vec2, ground: &Ground, st: &Standing) -> Option<Frame> {
    let wanted = Frame::yaw_towards(if way.length_squared() > 1e-6 { way.normalize() } else { Vec2::new(0., -1.) });
    // The spacing comes first (a clear foreground never draws the row tighter); at each, a turn with a clear foreground.
    SQUEEZES.iter().find_map(|&scale| {
        clear_first(|foreground| turn_options().iter().find_map(|&(_, k, _)| {
            let frame = Frame::at_red_scaled(red, red_local, wanted + (k as f32 * TURN_STEP).to_radians(), scale);
            (standing_breaks(frame, ground, st).is_none() && (!foreground || foreground_clear(frame, ground))).then_some(frame)
        }))
    })
}

/// The last resort, instead of the far set (owner, 0.17.2: "Some battles still load default bg"): the turn about RED (who never moves) that breaks
/// the least, a place off the walkable ground counting most, solid scenery next, a place more than a metre off his level least; the nearest to the
/// wanted way among equals. The camera's own clear_view shortens its boom where scenery is in the way.
pub(super) fn find_forced(red: Vec3, red_local: Vec3, way: Vec2, ground: &Ground, st: &Standing) -> Frame {
    let wanted = Frame::yaw_towards(if way.length_squared() > 1e-6 { way.normalize() } else { Vec2::new(0., -1.) });
    let score = |frame: Frame| -> usize {
        let mut s = 0;
        for p in st.points.iter().chain(st.free) {
            let w = frame.world(*p);
            s += 100 * usize::from(!(ground.walkable)(w.x.round() as i32, w.z.round() as i32)) + 10 * usize::from((ground.solid)(w.x, w.z)) + usize::from(((ground.height)(w.x, w.z) - frame.origin.y).abs() > LEVEL_STEP);
        }
        s
    };
    SQUEEZES
        .iter()
        .flat_map(|&scale| turn_options().into_iter().map(move |(_, k, _)| Frame::at_red_scaled(red, red_local, wanted + (k as f32 * TURN_STEP).to_radians(), scale)))
        .min_by_key(|f| score(*f))
        .unwrap_or_else(|| Frame::at_red(red, red_local, wanted))
}

/// Why not even the standing places fit (the census's reason): the break nearest to fitting, over every turn and slide.
pub(super) fn standing_refusal(red: Vec3, red_local: Vec3, way: Vec2, ground: &Ground, st: &Standing) -> String {
    let wanted = Frame::yaw_towards(if way.length_squared() > 1e-6 { way.normalize() } else { Vec2::new(0., -1.) });
    let mut counts: std::collections::BTreeMap<String, usize> = Default::default();
    for (_, k, slide) in turn_options() {
        let yaw = wanted + (k as f32 * TURN_STEP).to_radians();
        let base = Frame::at_red(red, red_local, yaw);
        let along = Quat::from_rotation_y(yaw) * Vec3::NEG_Z;
        let frame = Frame { origin: base.origin + along * slide as f32, yaw, scale: 1. };
        if let Some(why) = standing_breaks(frame, ground, st) {
            // The words of the break without its coordinates, so the turns count together.
            let kind = why.split_once(" at ").map_or(why.clone(), |(a, rest)| format!("{a} {}", rest.split_once(' ').map_or("", |r| r.1)));
            *counts.entry(kind).or_default() += 1;
        }
    }
    counts.into_iter().max_by_key(|c| c.1).map_or_else(String::new, |(why, n)| format!("{n} turns/slides break it, most by: {why}"))
}

/// Why no turn of the row fits (the log line of a fallback to the far stage): over every turn and slide the one that breaks the fewest of its
/// sample points, and how many it breaks by each rule (cell not walkable, solid scenery, ground not level within `LEVEL_SLOPE`).
pub(super) fn refusal(red: Vec3, red_local: Vec3, way: Vec2, double: bool, ground: &Ground) -> String {
    let wanted = Frame::yaw_towards(if way.length_squared() > 1e-6 { way.normalize() } else { Vec2::new(0., -1.) });
    let half = if double { HALF_WIDTH_DOUBLE } else { HALF_WIDTH };
    let mut best: Option<(usize, usize, usize, usize, usize)> = None;
    for k in -11..=12 {
        for slide in 0..=0 {
            let yaw = wanted + (k as f32 * TURN_STEP).to_radians();
            let base = Frame::at_red(red, red_local, yaw);
            let frame = Frame { origin: base.origin + Quat::from_rotation_y(yaw) * Vec3::NEG_Z * slide as f32, yaw, scale: 1. };
            let (mut total, mut walk, mut solid, mut height) = (0, 0, 0, 0);
            let mut z = REACH_FRONT;
            while z <= REACH_BACK + 1e-3 {
                let mut x = -half;
                while x <= half + 1e-3 {
                    let p = frame.world(Vec3::new(x, 0., z));
                    let (w, s, h) = (!(ground.walkable)(p.x.round() as i32, p.z.round() as i32), (ground.solid)(p.x, p.z), ((ground.height)(p.x, p.z) - frame.origin.y).abs() > LEVEL_SLOPE);
                    total += 1;
                    (walk, solid, height) = (walk + usize::from(w), solid + usize::from(s), height + usize::from(h));
                    x += 0.5;
                }
                z += 0.5;
            }
            let broken = (0..total).len().min(walk + solid + height);
            if best.is_none_or(|b| broken < b.0) {
                best = Some((broken, total, walk, solid, height));
            }
        }
    }
    best.map_or_else(String::new, |(_, total, walk, solid, height)| format!("the best turn breaks {walk} of {total} sample points by walkability, {solid} by solid scenery, {height} by ground level"))
}

/// D-577 (owner 0.18.0, "some battles in small areas like ss anne room doesnt have space for all pkmn n trainers / start battles at a corner"): where a
/// battle stands in a room. One rule for every room: the row stands where RED does if its whole footprint (both trainers, both Pokemon and the camera at
/// home, the widest passes only) is free there; else it is centred in the room's largest free rectangle; else the room cannot hold it and the battle
/// takes the indoor far set. Never the squeezed or forced row: those put walls and furniture between the camera and the stage.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum RoomPlace {
    Fits(Frame),
    Recentred(Frame),
    Far,
}
/// The widest passes (the plain and the sloped one): a room's footprint never takes a thinner or a shorter row.
const ROOM_PASSES: usize = 2;
/// How close together a room may draw the people and Pokemon (Let's Go's indoor battles stand close): the stage's own spacing, then a little closer;
/// never closer, so the camera at home keeps its place on free ground. A room that cannot hold even that takes the far set.
pub(super) const ROOM_SQUEEZES: [f32; 3] = [1., 0.85, 0.7];

/// The largest rectangle of free cells of a `w` by `h` room, as (x0, z0, x1, z1) inclusive; the first largest (row by row) among equals.
pub(super) fn largest_free_rect(w: i32, h: i32, free: &dyn Fn(i32, i32) -> bool) -> Option<(i32, i32, i32, i32)> {
    let mut heights = vec![0i32; w.max(0) as usize];
    let mut best: Option<(i32, (i32, i32, i32, i32))> = None;
    for z in 0..h {
        for x in 0..w {
            heights[x as usize] = if free(x, z) { heights[x as usize] + 1 } else { 0 };
        }
        for x in 0..w {
            let mut low = i32::MAX;
            for x1 in x..w {
                low = low.min(heights[x1 as usize]);
                if low == 0 {
                    break;
                }
                let area = low * (x1 - x + 1);
                if best.is_none_or(|b| area > b.0) {
                    best = Some((area, (x, z - low + 1, x1, z)));
                }
            }
        }
    }
    best.map(|b| b.1)
}

/// Where the battle stands in a room of `size` cells on `ground` (see `RoomPlace`).
pub(super) fn room_place(red: Vec3, red_local: Vec3, way: Vec2, double: bool, ground: &Ground, size: (i32, i32)) -> RoomPlace {
    let wanted = wanted_yaw(way);
    let passes = &PASSES[..ROOM_PASSES];
    // Where RED stands, only the row turns about him.
    let here = ROOM_SQUEEZES.iter().find_map(|&scale| {
        passes.iter().find_map(|pass| {
            turn_options().iter().find_map(|&(_, k, _)| {
                let frame = Frame::at_red_scaled(red, red_local, wanted + (k as f32 * TURN_STEP).to_radians(), scale);
                fits_pass(frame, double, ground, pass).then_some(frame)
            })
        })
    });
    if let Some(frame) = here {
        return RoomPlace::Fits(frame);
    }
    match recentred(wanted, double, ground, size, true) {
        Some(frame) => RoomPlace::Recentred(frame),
        None => RoomPlace::Far,
    }
}

fn wanted_yaw(way: Vec2) -> f32 {
    Frame::yaw_towards(if way.length_squared() > 1e-6 { way.normalize() } else { Vec2::new(0., -1.) })
}

/// The row as the largest free rectangle alone holds it: what a room that had its row there keeps.
#[cfg(test)]
pub(super) fn recentred_in_largest(way: Vec2, double: bool, ground: &Ground, size: (i32, i32)) -> Option<Frame> {
    recentred(wanted_yaw(way), double, ground, size, false)
}

/// The row centred in the room's largest free rectangle, along the way nearest `wanted` (the four ways of the grid) on which it fits.
/// A room that cannot hold it there (a shallow floor whose one long stretch runs beside the rectangle, or out through the way in) is
/// searched whole, nearest the rectangle's middle first.
fn recentred(wanted: f32, double: bool, ground: &Ground, size: (i32, i32), beyond: bool) -> Option<Frame> {
    let free = |x: i32, z: i32| (ground.walkable)(x, z) && !(ground.solid)(x as f32, z as f32);
    let (x0, z0, x1, z1) = largest_free_rect(size.0, size.1, &free)?;
    let (cx, cz) = ((x0 + x1) as f32 / 2., (z0 + z1) as f32 / 2.);
    // Candidate row middles on the half-metre grid of a rectangle of cells, nearest the free rectangle's middle first.
    let spots = |x0: i32, z0: i32, x1: i32, z1: i32| {
        let mut spots: Vec<(f32, f32)> = Vec::new();
        let mut z = z0 as f32;
        while z <= z1 as f32 + 1e-3 {
            let mut x = x0 as f32;
            while x <= x1 as f32 + 1e-3 {
                spots.push((x, z));
                x += 0.5;
            }
            z += 0.5;
        }
        spots.sort_by(|a, b| ((a.0 - cx).powi(2) + (a.1 - cz).powi(2)).total_cmp(&((b.0 - cx).powi(2) + (b.1 - cz).powi(2))));
        spots
    };
    let mut yaws: Vec<f32> = (0..4).map(|q| q as f32 * std::f32::consts::FRAC_PI_2).collect();
    let apart = |y: f32| (y - wanted + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI;
    yaws.sort_by(|a, b| apart(*a).abs().total_cmp(&apart(*b).abs()));
    let search = |spots: Vec<(f32, f32)>, could: &dyn Fn(f32, f32, f32, f32) -> bool| {
        for &scale in &ROOM_SQUEEZES {
            for pass in &PASSES[..ROOM_PASSES] {
                for &(x, z) in &spots {
                    let y = (ground.height)(x, z) + 0.025;
                    for &yaw in &yaws {
                        if !could(x, z, yaw, scale) {
                            continue;
                        }
                        // The row's middle (z 0.5 of the frame, between the people) on the spot.
                        let turn = Quat::from_rotation_y(yaw) * Vec3::new(0., 0., (REACH_BACK + REACH_FRONT) / 2. * scale);
                        let frame = Frame { origin: Vec3::new(x - turn.x, y, z - turn.z), yaw, scale };
                        if fits_pass(frame, double, ground, pass) {
                            return Some(frame);
                        }
                    }
                }
            }
        }
        None
    };
    // Nearly every row asked for cannot stand: each is first asked, from one count of the shut cells, whether the cells well inside its
    // footprint are all free. What that turns away, `fits_pass` would too, after up to some 80 asks of the ground.
    let (w, h) = (size.0.max(0) as usize, size.1.max(0) as usize);
    let mut shut = vec![0u32; (w + 1) * (h + 1)];
    for z in 0..h {
        for x in 0..w {
            shut[(z + 1) * (w + 1) + x + 1] = u32::from(!free(x as i32, z as i32)) + shut[z * (w + 1) + x + 1] + shut[(z + 1) * (w + 1) + x] - shut[z * (w + 1) + x];
        }
    }
    let half = if double { HALF_WIDTH_DOUBLE } else { HALF_WIDTH };
    let could = |x: f32, z: f32, yaw: f32, scale: f32| {
        // Half a cell inside the footprint's sides and ends.
        let across = (half * scale - 0.5).max(0.);
        let along = ((REACH_BACK - REACH_FRONT) / 2. * scale - 0.5).max(0.);
        let (ex, ez) = if yaw.sin().abs() > 0.5 { (along, across) } else { (across, along) };
        let (a, b, c, d) = ((x - ex).round() as i64, (z - ez).round() as i64, (x + ex).round() as i64, (z + ez).round() as i64);
        if a < 0 || b < 0 || c >= w as i64 || d >= h as i64 {
            return false;
        }
        let at = |x: i64, z: i64| shut[z as usize * (w + 1) + x as usize];
        at(c + 1, d + 1) + at(a, b) == at(a, d + 1) + at(c + 1, b)
    };
    search(spots(x0, z0, x1, z1), &could).or_else(|| if beyond { search(spots(0, 0, size.0 - 1, size.1 - 1), &could) } else { None })
}

#[cfg(test)]
mod picture_tests {
    use super::*;

    /// C23: what stands in a turned row's picture is the row's reach and width in the row's own turn, with the margin; the rest of the field is not in it.
    #[test]
    fn the_picture_is_the_rows_reach_in_its_own_turn() {
        let frame = Frame { origin: Vec3::new(10., 0., 10.), yaw: std::f32::consts::FRAC_PI_2, scale: 1. };
        let at = |x: f32, z: f32| frame.world(Vec3::new(x, 0., z));
        assert!(in_strip(frame, at(0., 0.), false) && in_strip(frame, at(0., REACH_BACK), false) && in_strip(frame, at(0., REACH_FRONT), false));
        assert!(!in_strip(frame, at(0., REACH_BACK + 3.), false) && !in_strip(frame, at(0., REACH_FRONT - 3.), false));
        assert!(!in_strip(frame, at(HALF_WIDTH + 2., 0.), false), "beside the row");
        assert!(in_strip(frame, at(HALF_WIDTH_DOUBLE, 0.), true) && !in_strip(frame, at(HALF_WIDTH_DOUBLE, 0.), false));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn open_water_is_water_with_no_rock_out_of_it() {
        let water = |x: i32, _: i32| x < 3;
        // (a rock in cell 1 whose top stands 0.6 over a surface at 2; one in cell 2 that stays 0.1 over it)
        let tops = [(1_i32, 2.6_f32), (2, 2.1)];
        let near = |p: Vec3, r: f32| tops.iter().any(|&(x, top)| (p.x - x as f32).abs() < 0.5 && p.y - r < top);
        let open = |x| open_water(x, 0, 2., &water, &near);
        assert_eq!([open(0), open(1), open(2), open(3)], [true, false, true, false]);
    }

    /// A room whose largest free rectangle is too short for the row, and a narrower, longer stretch beside it that holds it: the row
    /// stands on that stretch, not on the far set.
    #[test]
    fn a_room_holds_the_row_outside_its_largest_rectangle() {
        // x 1..=8, z 1..=4 is the largest rectangle (32 cells, 8 m long); x 10..=11, z 0..=12 the long one (26 cells).
        let free = |x: i32, z: i32| ((1..=8).contains(&x) && (1..=4).contains(&z)) || ((10..=11).contains(&x) && (0..=12).contains(&z));
        let ground_free = open(&free, &|_, _| false, &|_, _| 0.);
        assert_eq!(largest_free_rect(14, 14, &free), Some((1, 1, 8, 4)), "the made room's largest rectangle");
        let place = room_place(Vec3::new(4., 0., 2.), Vec3::new(-0.3, 0., 3.9), Vec2::new(0., -1.), false, &ground_free, (14, 14));
        let RoomPlace::Recentred(frame) = place else { panic!("the far set, with room for the row at x 10..11") };
        // (`fits_pass` samples the row every half metre from its front: its last sample is 0.3 short of REACH_BACK)
        for z in [REACH_FRONT, 0., REACH_BACK - 0.5] {
            let p = frame.world(Vec3::new(0., 0., z));
            assert!(free(p.x.round() as i32, p.z.round() as i32) && p.x > 9., "{p:?} is not on the long stretch");
        }
    }

    /// The search's cost, by rule: the spots are the half-metre points of the rectangle searched (about 4 a cell), each tried 4 ways, at 3
    /// sizes, in 2 passes: 96 rows a cell, each up to some 150 asks of the ground. Over a whole 40 by 40 room that is past 150,000 rows.
    /// The bound: the whole room is first counted once (W by H asks), and only a spot whose inner footprint is free is tried.
    #[test]
    fn a_big_room_with_no_place_for_the_row_is_answered_without_trying_every_turn() {
        let asked = std::cell::Cell::new(0usize);
        let free = |x: i32, z: i32| {
            asked.set(asked.get() + 1);
            (1..=8).contains(&x) && (1..=3).contains(&z)
        };
        let ground_free = open(&free, &|_, _| false, &|_, _| 0.);
        let place = room_place(Vec3::new(4., 0., 2.), Vec3::new(-0.3, 0., 3.9), Vec2::new(0., -1.), false, &ground_free, (40, 40));
        assert_eq!(place, RoomPlace::Far);
        // the two counts of the room (1,600 each) and the rows of the 8 by 3 rectangle alone
        assert!(asked.get() < 15_000, "the ground was asked {} times", asked.get());
    }

    fn open<'a>(walkable: &'a dyn Fn(i32, i32) -> bool, solid: &'a dyn Fn(f32, f32) -> bool, height: &'a dyn Fn(f32, f32) -> f32) -> Ground<'a> {
        Ground { walkable, solid, height }
    }

    #[test]
    fn a_frames_points_go_out_and_come_back() {
        let f = Frame { origin: Vec3::new(10., 2., 7.), yaw: 0.9, scale: 1. };
        let p = Vec3::new(1.5, 0.3, -2.);
        assert!((f.to_stage(f.from_stage(STAGE + p)) - (STAGE + p)).length() < 1e-4);
        // The row's far end (-Z) points the way the yaw was asked for.
        let way = Vec2::new(1., 0.);
        let g = Frame { origin: Vec3::ZERO, yaw: Frame::yaw_towards(way), scale: 1. };
        let far = g.dir(Vec3::NEG_Z);
        assert!((far.x - 1.).abs() < 1e-5 && far.z.abs() < 1e-5, "{far:?}");
    }

    #[test]
    fn the_row_stands_on_red_and_runs_the_way_asked() {
        let red = Vec3::new(16., 0., 9.);
        let local = Vec3::new(-0.3, 0., 3.9);
        let open_ground = open(&|_, _| true, &|_, _| false, &|_, _| 0.);
        let f = find(red, local, Vec2::new(1., 0.), false, &open_ground, &|_| true).unwrap();
        let at = f.world(local);
        assert!((at - red).length() < 1e-4, "RED stands on his own place when nothing is in the way: {at:?}");
        let foe = f.world(Vec3::new(0., 0., -2.2));
        assert!(foe.x > red.x + 4. && (foe.z - red.z).abs() < 0.7, "the foe's Pokemon stands ahead of him: {foe:?}");
    }

    /// BC-8: on open ground the arc keeps its whole range; a wall 3 m to the right of the stage's middle ends it before the eye reaches the
    /// wall; ground that rises to the eye's own height ends it too.
    #[test]
    fn the_arc_stops_before_a_wall_or_a_rise() {
        let aim = Vec3::new(50., 0.45, 40.);
        // The eye 6.7 m back from the middle, turned `degrees` to the right, 1.5 m up (the wide view's own place, as a plain turn).
        let eye_at = |deg: f32| aim + Quat::from_rotation_y(deg.to_radians()) * Vec3::new(0., 1.05, 6.6);
        let open_ground = open(&|_, _| true, &|_, _| false, &|_, _| 0.);
        assert_eq!(arc_room_of(&eye_at, aim, 36., &open_ground), 36.);
        let wall = |x: f32, _z: f32| x > 53.;
        let walled = open(&|_, _| true, &wall, &|_, _| 0.);
        let far = arc_room_of(&eye_at, aim, 36., &walled);
        assert!(far >= 6. && far < 27., "a wall 3 m to the right ends the arc before the eye is there: {far}");
        assert!(eye_at(far).x - aim.x <= 3., "{far}");
        // A bank rising to the eye's height on the right.
        let bank = |x: f32, _z: f32| if x > 52.5 { 1.6 } else { 0. };
        let banked = open(&|_, _| true, &|_, _| false, &bank);
        let far = arc_room_of(&eye_at, aim, 36., &banked);
        assert!(far < 36., "{far}");
    }

    /// A ledge step (a metre) on the cells round the far lower corner of the straight row's camera foreground (`foreground_clear`'s corner
    /// sample), and nowhere else: the row's own ground is open and level whichever way it turns.
    fn corner_ledge(red: Vec3, local: Vec3, way: Vec2) -> (Frame, Vec2) {
        let straight = Frame::at_red(red, local, Frame::yaw_towards(way));
        let p = straight.world(Vec3::new(-4., 0., 7.5));
        (straight, Vec2::new(p.x, p.z))
    }

    /// 0.18.0, "Battles in the world" (BUG-96f02404): a ledge (a step of a metre) in the camera's lower corner is no place for the row's camera.
    /// With a ledge in the straight row's foreground, the row turns (never moves RED) to a way that leaves the foreground clear.
    #[test]
    fn the_row_is_laid_where_the_cameras_foreground_has_no_ledge() {
        let red = Vec3::new(16., 0., 9.);
        let local = Vec3::new(-0.3, 0., 3.9);
        let way = Vec2::new(1., 0.);
        let (straight, corner) = corner_ledge(red, local, way);
        let ledge = move |x: f32, z: f32| if (Vec2::new(x, z) - corner).length() < 0.7 { 1.0 } else { 0. };
        let ground = open(&|_, _| true, &|_, _| false, &ledge);
        assert!(fits_pass(straight, false, &ground, &PASSES[0]) && !foreground_clear(straight, &ground), "the straight row fits, the ledge in its foreground");
        let f = find(red, local, way, false, &ground, &|_| true).expect("a row stands");
        assert!(foreground_clear(f, &ground), "the camera's foreground is clear of the ledge: {f:?}");
        assert!((f.world(local) - red).length() < 1e-4, "RED stays where he stands");
        // On open ground the row's own turn is unchanged: the straight one.
        let flat = open(&|_, _| true, &|_, _| false, &|_, _| 0.);
        let g = find(red, local, way, false, &flat, &|_| true).unwrap();
        assert!(foreground_clear(g, &flat) && (g.yaw - straight.yaw).abs() < 1e-5, "{g:?}");
    }

    /// BUG-96f02404: the finders that lay the row by its standing places alone (`find_standing`, and `find_squeezed` at each spacing) take a
    /// turn with a clear foreground first by the same rule, RED where he stands.
    #[test]
    fn the_standing_finders_turn_the_row_away_from_a_ledge_in_the_foreground_too() {
        let red = Vec3::new(16., 0., 9.);
        let local = Vec3::new(-0.3, 0., 3.9);
        let way = Vec2::new(1., 0.);
        let (straight, corner) = corner_ledge(red, local, way);
        let ledge = move |x: f32, z: f32| if (Vec2::new(x, z) - corner).length() < 0.7 { 1.0 } else { 0. };
        let ground = open(&|_, _| true, &|_, _| false, &ledge);
        assert!(!foreground_clear(straight, &ground));
        let points = [local, Vec3::new(0., 0., 2.2), Vec3::new(0., 0., -2.2)];
        let st = Standing { points: &points, free: &[], line_end: -2.2, trainer_at: None };
        for (name, f) in [("find_standing", find_standing(red, local, way, &ground, &st)), ("find_squeezed", find_squeezed(red, local, way, &ground, &st))] {
            let f = f.unwrap_or_else(|| panic!("{name}: a row stands"));
            assert!(foreground_clear(f, &ground), "{name}: the camera's foreground is clear of the ledge: {f:?}");
            assert!((f.world(local) - red).length() < 1e-4, "{name}: RED stays where he stands");
            assert_eq!(f.scale, 1., "{name}: a clear foreground never draws the row tighter here");
        }
    }

    #[test]
    fn a_wall_ahead_turns_the_row_and_never_moves_red() {
        // RED faces east with a wall 6 m ahead: the row (about 9 m ahead of him) turns; RED stays exactly where he stands (a slide would move him).
        let red = Vec3::new(16., 0., 9.);
        let local = Vec3::new(-0.3, 0., 3.9);
        let wall = |x: f32, _z: f32| x > 22.;
        let g = open(&|_, _| true, &wall, &|_, _| 0.);
        let f = find(red, local, Vec2::new(1., 0.), false, &g, &|_| true).unwrap();
        assert!((f.world(local) - red).length() < 1e-4, "RED has not moved: {:?}", f.world(local));
        assert!(f.yaw != Frame::yaw_towards(Vec2::new(1., 0.)), "the row turned");
    }

    #[test]
    fn a_blocked_way_turns_the_row_and_a_closed_place_gives_none() {
        let red = Vec3::new(16., 0., 9.);
        let local = Vec3::new(-0.3, 0., 3.9);
        // Solid scenery to the east and north-east, from 3 m on: the row turns (under a quarter turn, the foe's side still toward the way) to the nearest free way.
        let wall = |x: f32, z: f32| x > 19. && x < 60. && z < 12.;
        let g = open(&|_, _| true, &wall, &|_, _| 0.);
        let f = find(red, local, Vec2::new(1., 0.), false, &g, &|_| true).unwrap();
        assert!(f.yaw != Frame::yaw_towards(Vec2::new(1., 0.)));
        assert!(fits(f, false, &g, LEVEL, false));
        // Only RED's own cell stands free: no turn fits.
        let cell = |x: i32, z: i32| (x, z) == (16, 9);
        assert!(find(red, local, Vec2::new(1., 0.), false, &open(&cell, &|_, _| false, &|_, _| 0.), &|_| true).is_none());
        // Ground that rises away from him on every side does not fit either.
        let hill = |x: f32, z: f32| ((x - 16.).abs() + (z - 9.).abs()).min(3.) * 0.5;
        assert!(find(red, local, Vec2::new(1., 0.), false, &open(&|_, _| true, &|_, _| false, &hill), &|_| true).is_none());
    }
    #[test]
    fn a_bridge_with_water_on_both_sides_still_holds_the_battle() {
        // A bridge one cell wide along z (x = 16): no whole row fits (the water beside it is not walkable), yet RED, his Pokemon and the foe's
        // stand on the deck, so the battle stands on it, running along the bridge.
        let red = Vec3::new(16., 0.5, 9.);
        let local = Vec3::new(-0.3, 0., 3.9);
        let deck = |x: i32, _z: i32| x == 16;
        let g = open(&deck, &|_, _| false, &|_, _| 0.5);
        assert!(find(red, local, Vec2::new(0., -1.), false, &g, &|_| true).is_none(), "a whole row needs more than the bridge");
        let points = [Vec3::new(0., 0., 1.6), Vec3::new(0., 0., -2.2), local];
        let st = Standing { points: &points, free: &[], line_end: -2.2, trainer_at: None };
        let f = find_standing(red, local, Vec2::new(0., -1.), &g, &st).expect("the standing places fit on the deck");
        assert!(standing_breaks(f, &g, &st).is_none());
        // Every place is on the deck's line: a row across it fails.
        assert!((f.yaw - Frame::yaw_towards(Vec2::new(0., -1.))).abs() < 0.3 || (f.yaw - Frame::yaw_towards(Vec2::new(0., 1.))).abs() < 0.3, "the row runs along the bridge: {}", f.yaw);
        // Solid scenery on the deck both ways from him stops it.
        let post = |x: f32, z: f32| (x - 16.).abs() < 0.6 && (z - 9.).abs() > 1.5;
        let blocked = open(&deck, &post, &|_, _| 0.5);
        assert!(find_standing(red, local, Vec2::new(0., -1.), &blocked, &st).is_none());
    }
    #[test]
    fn a_closed_place_still_gets_a_turn_about_red_and_never_the_far_set() {
        let red = Vec3::new(16., 0., 9.);
        let local = Vec3::new(-0.3, 0., 3.9);
        // Only RED's own cell is walkable: nothing fits, yet a battle has its place: the turn that breaks least, RED where he stands.
        let cell = |x: i32, z: i32| (x, z) == (16, 9);
        let g = open(&cell, &|_, _| false, &|_, _| 0.);
        let points = [Vec3::new(0., 0., 1.6), Vec3::new(0., 0., -2.2), local];
        let st = Standing { points: &points, free: &[], line_end: -2.2, trainer_at: None };
        assert!(find_standing(red, local, Vec2::new(1., 0.), &g, &st).is_none());
        let f = find_forced(red, local, Vec2::new(1., 0.), &g, &st);
        assert!((f.world(local) - red).length() < 1e-4, "RED has not moved");
    }
    #[test]
    fn a_narrow_room_squeezes_the_row_before_it_stands_anyone_in_a_wall() {
        // A corridor three cells long along z (x = 16): the stage's spacing does not fit, a closer one does, RED where he stands.
        let red = Vec3::new(16., 0., 12.);
        let local = Vec3::new(-0.3, 0., 3.9);
        let hall = |x: i32, z: i32| x == 16 && (9..=13).contains(&z);
        let g = open(&hall, &|_, _| false, &|_, _| 0.);
        let points = [Vec3::new(0., 0., 1.6), Vec3::new(0., 0., -2.2), local];
        let st = Standing { points: &points, free: &[], line_end: -2.2, trainer_at: None };
        assert!(find_standing(red, local, Vec2::new(0., -1.), &g, &st).is_none(), "the stage's own spacing needs more than five cells");
        let f = find_squeezed(red, local, Vec2::new(0., -1.), &g, &st).expect("a closer row fits");
        assert!(f.scale < 1. && (f.world(local) - red).length() < 1e-4);
    }
}

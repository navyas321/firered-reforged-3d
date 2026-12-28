//! Let's Go's waiting cameras: the clips the battle plays between moves.

use crate::battle_seen::{self, Body, View};

#[derive(Clone, Debug, Default, serde::Deserialize)]
pub struct Clip {
    pub name: String,
    pub fps: f32,
    pub avoid: Vec<String>,
    pub fov: Lens,
    pub position: Vec<[f32; 3]>,
    pub rotation: Vec<[f32; 4]>,
    /// Whom the clip is by: 0 the arena; an odd number a Pokemon, an even one a trainer; 1 and 2 the player's side, 3 and 4 the foe's,
    /// 5 and 6 either (a reading of the table's numbers).
    #[serde(default)]
    pub subject: u32,
    /// The point of the one it is by that its places are told from: 0 the feet, 3 the head, else the middle (a reading).
    #[serde(default)]
    pub anchor: u32,
    /// How much farther off the camera stands for each of the four sizes of Pokemon.
    #[serde(default)]
    pub size: [f32; 4],
    /// Of a send-out's track: the frame the ball is thrown at and the frame the Pokemon appears at (0, 0: no such moments).
    #[serde(default)]
    pub throw: f32,
    #[serde(default)]
    pub appear: f32,
    /// A clip by one of them that cuts its head off (`fitted`): a battle does not open on it.
    #[serde(skip)]
    pub cuts_head: bool,
    /// As this battle plays it, a foe is not whole in it (`fitted`): a battle does not open on it.
    #[serde(skip)]
    pub hides_foe: bool,
}

/// One who stands in the battle: where (its feet, from the arena's middle), which way it faces (radians about y; 0 looks along +z), how
/// tall it is, whether it is on the player's side and whether it is a person.
#[derive(Clone, Copy, Debug)]
pub struct Battler {
    pub at: [f32; 3],
    pub yaw: f32,
    pub height: f32,
    pub own: bool,
    pub trainer: bool,
    /// It is there to be seen: not gone, not inside its ball, its send-out opened (D-2023).
    pub stands: bool,
}

/// The clips as this battle can play them, one for each of the table's, and whether it may: an arena clip as it is, if it keeps every
/// Pokemon; a Pokemon's or a trainer's carried to that one's place, if it keeps that one.
pub fn fitted(clips: &[Clip], battlers: &[Battler], safe: Safe, walls: &[[[f32; 3]; 3]]) -> (Vec<Clip>, Vec<bool>) {
    fitted_by(clips, battlers, safe, walls, &|clip, _| (clip.clone(), true))
}

/// `fitted`, each clip also asked of the place the battle stands in: `also` is given the clip and the ones it must keep, and returns
/// it as it will play and whether it may (out of doors: `battle_sight`, D-1815).
pub fn fitted_by(clips: &[Clip], battlers: &[Battler], safe: Safe, walls: &[[[f32; 3]; 3]], also: &dyn Fn(&Clip, &[Battler]) -> (Clip, bool)) -> (Vec<Clip>, Vec<bool>) {
    // Only what stands high enough to stand in front of a body: the floor and what lies on it hide no one.
    let walls: Vec<[[f32; 3]; 3]> = walls.iter().copied().filter(|t| t.iter().any(|v| v[1] > WALL_OVER)).collect();
    let pokemon: Vec<([f32; 3], f32)> = battlers.iter().filter(|b| !b.trainer).map(|b| (b.at, b.height)).collect();
    let foes: Vec<([f32; 3], f32)> = battlers.iter().filter(|b| !b.trainer && !b.own).map(|b| (b.at, b.height)).collect();
    clips
        .iter()
        .map(|clip| {
            // (a foe that does not stand is not there to be hidden)
            let asked = |mut played: Clip, may: bool| {
                played.hides_foe = !all_seen(&played, battlers.iter().filter(|b| !b.trainer && !b.own && b.stands), battlers, safe);
                (played, may)
            };
            if clip.subject == 0 {
                // The first view draws back from a tall head (the line's rule), and the sight test then judges what will be played.
                let drawn = if clip.name == FIRST && !keeps(clip, &pokemon, safe) { drawn_back(clip, &pokemon) } else { clip.clone() };
                let all: Vec<Battler> = battlers.iter().filter(|b| !b.trainer).copied().collect();
                let (played, may) = also(&drawn, &all);
                // (an arena clip is told from no one: it may play where every Pokemon of the battle stands and is SEEN, D-2023)
                let both = all.iter().all(|b| b.stands) && all_seen(&drawn, all.iter(), battlers, safe);
                return asked(played, may && both && clear(&drawn, &pokemon, &walls));
            }
            let (trainer, side) = (clip.subject % 2 == 0, (clip.subject - 1) / 2);
            // (never told from one who does not stand: the own one in its ball, the foe gone)
            let may = |b: &&Battler| b.stands && b.trainer == trainer && (side >= 2 || b.own == (side == 0));
            // Either side's: the foe's first, whom the player looks at.
            let by = battlers.iter().filter(may).filter(|b| !b.own).chain(battlers.iter().filter(may).filter(|b| b.own));
            for b in by {
                let mut carried = carry(clip, b);
                // (a Pokemon's face is not the whole picture: its clip stands back until its head is in, BUG-5e1a7b8f)
                if !b.trainer && !(inside(&carried, &[(b.at, b.height)], safe, true) && all_kept(&carried, b, battlers, safe)) {
                    carried = drawn_back(&carried, &[(b.at, b.height)]);
                }
                // (a trainer's clip never shows a Pokemon with its head over the picture's top: the tallest kind stands whole)
                if b.trainer && cuts_a_head(&carried, &pokemon, safe) {
                    continue;
                }
                if all_kept(&carried, b, battlers, safe) && clear(&carried, &[(b.at, b.height)], &walls) {
                    let (mut played, may) = also(&carried, std::slice::from_ref(b));
                    if may {
                        played.cuts_head = !inside(&carried, &[(b.at, b.height)], safe, true);
                        return asked(played, true);
                    }
                }
            }
            (clip.clone(), false)
        })
        .unzip()
}

/// The room one of them takes, by its height (a person's by his own).
fn body(b: &Battler) -> Body {
    Body { feet: b.at, reach: if b.trainer { 0.35 } else { (0.4 * b.height).clamp(0.15, 1.2) }, top: b.height }
}

/// The view of frame `i` of `clip`, with that frame's own lens.
fn view_of(clip: &Clip, i: usize) -> View {
    let fov = match &clip.fov {
        Lens::One(f) => *f,
        Lens::Each(f) => f[i.min(f.len() - 1)],
    };
    View { eye: clip.position[i], forward: turned(clip.rotation[i], [0., 0., -1.]), fov }
}

fn others_than(b: &Battler, all: &[Battler]) -> Vec<Body> {
    all.iter().filter(|o| o.stands && (o.at != b.at || o.trainer != b.trainer)).map(body).collect()
}

/// Whether each of `who` is SEEN in every frame of `clip` (`battle_seen`).
fn all_seen<'a>(clip: &Clip, who: impl Iterator<Item = &'a Battler>, all: &[Battler], safe: Safe) -> bool {
    who.into_iter().all(|b| {
        let others = others_than(b, all);
        (0..clip.position.len()).all(|i| battle_seen::seen(view_of(clip, i), body(b), &others, safe))
    })
}

/// Whether the one a clip is told from is KEPT in every frame of it (`battle_seen`).
fn all_kept(clip: &Clip, b: &Battler, all: &[Battler], safe: Safe) -> bool {
    let others = others_than(b, all);
    (0..clip.position.len()).all(|i| battle_seen::kept(view_of(clip, i), body(b), &others, safe))
}

/// A clip stood farther back in each frame as far as the heads need (`holds_head`): the one a battle starts on, and a Pokemon's own.
fn drawn_back(clip: &Clip, battlers: &[([f32; 3], f32)]) -> Clip {
    let mut out = clip.clone();
    for (i, eye) in out.position.iter_mut().enumerate() {
        let pose = at(clip, i as f32);
        *eye = battlers.iter().fold(pose, |p, &(feet, height)| holds_head(p, feet, height)).eye;
    }
    out
}

/// How high over the arena's middle a face must reach to count as a wall (metres).
const WALL_OVER: f32 = 1.0;
/// How many frames of a clip apart the walls are asked for (the last frame always).
const WALL_EVERY: usize = 6;

/// Whether nothing of `walls` stands between the camera and the middle of any of `battlers`, along the clip's whole slide: a camera
/// behind a Gym's wall shows the wall and none of the fight, whatever its lens would hold.
fn clear(clip: &Clip, battlers: &[([f32; 3], f32)], walls: &[[[f32; 3]; 3]]) -> bool {
    let last = clip.position.len().saturating_sub(1);
    (0..clip.position.len()).filter(|i| i % WALL_EVERY == 0 || *i == last).all(|i| {
        let eye = clip.position[i];
        battlers.iter().all(|&(feet, height)| !walls.iter().any(|t| meets(eye, [feet[0], feet[1] + height / 2., feet[2]], t)))
    })
}

/// Whether the line from `a` to `b` passes through the triangle (Moller and Trumbore's test).
fn meets(a: [f32; 3], b: [f32; 3], t: &[[f32; 3]; 3]) -> bool {
    let sub = |p: [f32; 3], q: [f32; 3]| [p[0] - q[0], p[1] - q[1], p[2] - q[2]];
    let dot = |p: [f32; 3], q: [f32; 3]| p[0] * q[0] + p[1] * q[1] + p[2] * q[2];
    let cross = |p: [f32; 3], q: [f32; 3]| [p[1] * q[2] - p[2] * q[1], p[2] * q[0] - p[0] * q[2], p[0] * q[1] - p[1] * q[0]];
    let (dir, one, two) = (sub(b, a), sub(t[1], t[0]), sub(t[2], t[0]));
    let across = cross(dir, two);
    let det = dot(one, across);
    if det.abs() < 1e-9 {
        return false;
    }
    let from = sub(a, t[0]);
    let u = dot(from, across) / det;
    let turned = cross(from, one);
    let v = dot(dir, turned) / det;
    let along = dot(two, turned) / det;
    u >= 0. && v >= 0. && u + v <= 1. && (0. ..=1.).contains(&along)
}

/// The height in metres at which each size of Pokemon but the first begins (a reading: Let's Go's own sizes are not read).
const SIZES: [f32; 3] = [0.6, 1., 1.6];

/// `clip`, told from the one it is by, as it stands in the arena beside `b`.
pub fn carry(clip: &Clip, b: &Battler) -> Clip {
    let size = SIZES.iter().filter(|&&from| b.height >= from).count();
    let far = if b.trainer || clip.size[size] <= 0. { 1. } else { clip.size[size] };
    let rise = match clip.anchor {
        0 => 0.,
        3 => b.height,
        _ => b.height / 2.,
    };
    let turn = [0., (b.yaw / 2.).sin(), 0., (b.yaw / 2.).cos()];
    let mut out = clip.clone();
    for p in &mut out.position {
        let way = turned(turn, p.map(|v| v * far));
        *p = [b.at[0] + way[0], b.at[1] + rise + way[1], b.at[2] + way[2]];
    }
    for q in &mut out.rotation {
        let ([ax, ay, az, aw], [x, y, z, w]) = (turn, *q);
        *q = [aw * x + ax * w + ay * z - az * y, aw * y - ax * z + ay * w + az * x, aw * z + ax * y - ay * x + az * w, aw * w - ax * x - ay * y - az * z];
    }
    out
}

/// `clip` seen in a mirror across its own middle (x for -x): the side it passes its subject on is the other one.
pub fn mirrored(clip: &Clip) -> Clip {
    let mut out = clip.clone();
    out.position.iter_mut().for_each(|p| p[0] = -p[0]);
    // (a turn in a mirror: its parts about the two axes the mirror does not keep change sign)
    out.rotation.iter_mut().for_each(|q| (q[1], q[2]) = (-q[1], -q[2]));
    out
}

/// One lens (radians) for the clip, or one a frame.
#[derive(Clone, Debug, serde::Deserialize)]
#[serde(untagged)]
pub enum Lens {
    One(f32),
    Each(Vec<f32>),
}

impl Default for Lens {
    fn default() -> Self {
        Lens::One(0.)
    }
}

/// Where the camera stands, which way it looks (a unit vector) and its lens (radians), in metres from the arena's middle.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pose {
    pub eye: [f32; 3],
    pub forward: [f32; 3],
    pub fov: f32,
}

/// The least height of the eye over the arena's floor, metres (`battle_sight`'s EYE_HEIGHT).
const OVER_FLOOR: f32 = 0.5;

/// `pose` with its eye no lower than the arena's lawn allows, still aimed through the point `ahead` metres along its own view. Some
/// of Let's Go's clips stand a hand under the floor, where the grass covers the picture.
pub fn off_the_floor(pose: Pose, ahead: f32) -> Pose {
    if pose.eye[1] >= OVER_FLOOR {
        return pose;
    }
    let eye = [pose.eye[0], OVER_FLOOR, pose.eye[2]];
    let to: [f32; 3] = std::array::from_fn(|a| pose.eye[a] + pose.forward[a] * ahead - eye[a]);
    let long = to.iter().map(|v| v * v).sum::<f32>().sqrt();
    Pose { eye, forward: to.map(|v| v / long), fov: pose.fov }
}

/// The clips of `battle/waiting.json` that can be played, by name; none for a text that is not the table.
pub fn parse(text: &str) -> Vec<Clip> {
    #[derive(serde::Deserialize)]
    struct Table {
        clips: Vec<Clip>,
    }
    let mut clips = serde_json::from_str::<Table>(text).map(|t| t.clips).unwrap_or_default();
    clips.retain(playable);
    clips.sort_by(|a, b| a.name.cmp(&b.name));
    clips
}

/// The send-out and entrance tracks of `battle/waiting.json` (`views`), by name.
pub fn parse_views(text: &str) -> Vec<Clip> {
    #[derive(serde::Deserialize)]
    struct Table {
        #[serde(default)]
        views: Vec<Clip>,
    }
    let mut views = serde_json::from_str::<Table>(text).map(|t| t.views).unwrap_or_default();
    views.retain(playable);
    views
}

fn playable(c: &Clip) -> bool {
    c.fps > 0. && !c.position.is_empty() && c.position.len() == c.rotation.len() && !matches!(&c.fov, Lens::Each(f) if f.is_empty())
}

/// The send-out track for battler `b` (FireRed's numbers: odd ones are the foe's, 2 and 3 a double's second) of `height` metres. Ours
/// has a shape for the Pokemon's build, taken by its height (a stand-in: Let's Go's own mark is not read).
pub fn send_out_name(b: usize, height: f32) -> &'static str {
    match b {
        0 if height < 0.5 => "out_ours_SS",
        0 if height < 1. => "out_ours_SM",
        0 if height < 1.6 => "out_ours_MM",
        0 => "out_ours_L",
        2 => "out_ours_2",
        1 => "out_theirs",
        _ => "out_theirs_2",
    }
}

/// Whether Let's Go opens a wild battle with this kind by its legendaries' camera.
pub fn legend(species: &str) -> bool {
    ["articuno", "zapdos", "moltres", "mewtwo", "snorlax"].iter().any(|k| species.eq_ignore_ascii_case(k))
}

/// The frame of a send-out's track `t` seconds into our send-out, whose ball leaves the hand at `release` and opens at `opens`: our two
/// moments meet the track's throw and appearing.
pub fn send_out_frame(clip: &Clip, t: f32, release: f32, opens: f32) -> f32 {
    if clip.appear <= clip.throw {
        t * clip.fps
    } else if t < release {
        clip.throw * t / release
    } else if t < opens {
        clip.throw + (clip.appear - clip.throw) * (t - release) / (opens - release)
    } else {
        clip.appear + (t - opens) * clip.fps
    }
}

/// Where the camera stands at `frame` of `clip` (between its frames; its last one after them).
pub fn at(clip: &Clip, frame: f32) -> Pose {
    let (i, k) = (frame.max(0.).floor() as usize, frame.max(0.).fract());
    let last = clip.position.len() - 1;
    let (i, j) = (i.min(last), (i + 1).min(last));
    let mix = |a: f32, b: f32| a + (b - a) * k;
    let fov = match &clip.fov {
        Lens::One(f) => *f,
        Lens::Each(f) => mix(f[i.min(f.len() - 1)], f[j.min(f.len() - 1)]),
    };
    Pose { eye: std::array::from_fn(|a| mix(clip.position[i][a], clip.position[j][a])), forward: turned(between(clip.rotation[i], clip.rotation[j], k), [0., 0., -1.]), fov }
}

/// The turn `k` of the way from `a` to `b`, by the shorter arc (between two neighbouring frames a straight mix made a unit again
/// is the arc to well under a hundredth of a degree).
fn between(a: [f32; 4], b: [f32; 4], k: f32) -> [f32; 4] {
    let near = if (0..4).map(|n| a[n] * b[n]).sum::<f32>() < 0. { -1. } else { 1. };
    let q: [f32; 4] = std::array::from_fn(|n| a[n] + (near * b[n] - a[n]) * k);
    let long = q.iter().map(|v| v * v).sum::<f32>().sqrt();
    q.map(|v| v / long)
}

/// A catch's view at `frame` of its clip: the clip stands on the spot the ball lands on (`ground`), turned about so its camera
/// is on the side `toward` points to from the ball.
pub fn at_ball(clip: &Clip, frame: f32, ground: [f32; 3], toward: [f32; 3]) -> Pose {
    let pose = at(clip, frame);
    let yaw = toward[0].atan2(toward[2]);
    let turn = [0., (yaw / 2.).sin(), 0., (yaw / 2.).cos()];
    let eye = turned(turn, pose.eye);
    Pose { eye: std::array::from_fn(|a| ground[a] + eye[a]), forward: turned(turn, pose.forward), fov: pose.fov }
}

/// The clip that starts a battle.
const FIRST: &str = "w_f_default";

/// The clip after `now`, of those that may be played (`ok`): the next in turn, by name, that `now` lets follow it; else the next that
/// may be played at all. Never `now` itself: None when there is no other.
fn after(clips: &[Clip], ok: &[bool], now: usize) -> Option<usize> {
    let n = clips.len();
    let turn = || (1..=n).map(|k| (now + k) % n).filter(|&i| ok.get(i) == Some(&true));
    turn().find(|&i| i != now && !clips[now].avoid.contains(&clips[i].name)).or_else(|| turn().find(|&i| i != now))
}

/// `v` turned by the quaternion `q` (x, y, z, w).
fn turned(q: [f32; 4], v: [f32; 3]) -> [f32; 3] {
    let cross = |a: [f32; 3], b: [f32; 3]| [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
    let u = [q[0], q[1], q[2]];
    let t = cross(u, v).map(|x| 2. * x);
    let w = cross(u, t);
    std::array::from_fn(|i| v[i] + q[3] * t[i] + w[i])
}

/// The lens the battle is seen through: the waiting clip's own, giving way to the game's by how far the camera has gone to another view
/// (`away`, 0 to 1).
pub fn lens(clip: Option<f32>, own: f32, away: f32) -> f32 {
    let away = away.clamp(0., 1.);
    clip.map_or(own, |f| f * (1. - away) + own * away)
}

/// What of the picture the battlers must stay in: its shape (width over height), the top of the text box and the two columns of cards
/// (left edge, right edge, bottom edge), all as shares of the picture.
#[derive(Clone, Copy, Debug)]
pub struct Safe {
    pub aspect: f32,
    pub bottom: f32,
    pub cards: [(f32, f32, f32); 2],
}

/// Whether `clip`, from its first frame to its last, keeps every battler (its feet's place, from the arena's middle, and its height) in the
/// picture, above the text box and out from under the cards.
pub fn keeps(clip: &Clip, battlers: &[([f32; 3], f32)], safe: Safe) -> bool {
    inside(clip, battlers, safe, true)
}

/// `keeps`, or with `head` false only the middle of each asked: a clip by one of them may come close enough to cut its head off.
fn inside(clip: &Clip, battlers: &[([f32; 3], f32)], safe: Safe, head: bool) -> bool {
    (0..clip.position.len()).all(|i| {
        let seen = |p: [f32; 3]| seen_at(clip, i, safe.aspect, p);
        // The middle of its body is what must be clear (a near Pokemon's feet may run under the text box's edge, as in Let's Go);
        // its head stays in the picture.
        battlers.iter().all(|&(feet, height)| {
            let (Some(middle), Some(top)) = (seen([feet[0], feet[1] + height / 2., feet[2]]), seen([feet[0], feet[1] + height, feet[2]])) else { return false };
            (0. ..=1.).contains(&middle.0) && (0. ..=safe.bottom).contains(&middle.1) && (!head || top.1 >= 0.) && !safe.cards.iter().any(|&(l, r, b)| (l..=r).contains(&middle.0) && middle.1 < b)
        })
    })
}

/// Where `p` stands in the picture of frame `i` of `clip`, as shares from its top left; none behind the eye.
fn seen_at(clip: &Clip, i: usize, aspect: f32, p: [f32; 3]) -> Option<(f32, f32)> {
    let dot = |a: [f32; 3], b: [f32; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
    let (eye, q) = (clip.position[i], clip.rotation[i]);
    let fov = match &clip.fov {
        Lens::One(f) => *f,
        Lens::Each(f) => f[i.min(f.len() - 1)],
    };
    let (ahead, right, up) = (turned(q, [0., 0., -1.]), turned(q, [1., 0., 0.]), turned(q, [0., 1., 0.]));
    let half = (fov / 2.).tan();
    let rel = std::array::from_fn(|a| p[a] - eye[a]);
    let z = dot(rel, ahead);
    (z > 0.3).then(|| (0.5 + dot(rel, right) / z / half / aspect / 2., 0.5 - dot(rel, up) / z / half / 2.))
}

/// Whether some frame of `clip` shows the body of one of `battlers` with its head over the picture's top.
fn cuts_a_head(clip: &Clip, battlers: &[([f32; 3], f32)], safe: Safe) -> bool {
    let shown = |p: Option<(f32, f32)>| p.is_some_and(|p| (0. ..=1.).contains(&p.0) && (0. ..=1.).contains(&p.1));
    (0..clip.position.len()).any(|i| {
        battlers.iter().any(|&(feet, height)| {
            let at = |share: f32| seen_at(clip, i, safe.aspect, [feet[0], feet[1] + height * share, feet[2]]);
            [0.25, 0.5, 0.75].iter().any(|&s| shown(at(s))) && at(1.).is_some_and(|top| top.1 < 0.)
        })
    })
}

/// How much of the picture stays over such a Pokemon's head.
const HEAD_ROOM: f32 = 0.04;

/// `pose` of a camera that opens a battle on one Pokemon (its feet's place and its height), with the whole of it under the picture's top.
/// The legendaries' camera is one path for all of them, a fixed way off: a taller one is seen from farther back along the camera's own
/// line of sight, so what stands in the middle of the picture stays there.
pub fn holds_head(pose: Pose, feet: [f32; 3], height: f32) -> Pose {
    let f = pose.forward;
    let level = (1. - f[1] * f[1]).max(1e-6).sqrt();
    let up = [-f[1] * f[0], 1. - f[1] * f[1], -f[1] * f[2]].map(|v| v / level);
    let head = [feet[0] - pose.eye[0], feet[1] + height - pose.eye[1], feet[2] - pose.eye[2]];
    let along = |v: [f32; 3]| (0..3).map(|a| head[a] * v[a]).sum::<f32>();
    let back = (along(up) / ((1. - 2. * HEAD_ROOM) * (pose.fov / 2.).tan()) - along(f)).max(0.);
    Pose { eye: std::array::from_fn(|a| pose.eye[a] - f[a] * back), ..pose }
}

/// Which clip plays and how far it is.
#[derive(Clone, Copy, Debug, Default)]
pub struct Waiting {
    pub now: Option<usize>,
    pub t: f32,
    /// Out of doors on the spot: no clip plays after itself, and a battle opens only with the foe whole. The arena is as it was.
    pub spot: bool,
}

impl Waiting {
    /// The waiting clip beside the battle's own answers: while `event` (a faint or a catch) has the camera there is no clip, and it
    /// starts again after it. A lean is no event: the clip goes on over it.
    pub fn beside(&mut self, event: bool, clips: &[Clip], ok: &[bool], dt: f32) -> Option<Pose> {
        if event {
            *self = Waiting::default();
            return None;
        }
        self.pose(clips, ok, dt)
    }

    /// `dt` seconds on, where the camera is, of the clips that may be played (`ok`, by `keeps`). None, and the game's own arc has the
    /// camera: without a table, with fewer than two clips that may (one alone would play after itself), or where none may open.
    pub fn pose(&mut self, clips: &[Clip], ok: &[bool], dt: f32) -> Option<Pose> {
        let may = |i: usize| i < clips.len() && ok.get(i) == Some(&true);
        if self.spot && (0..clips.len()).filter(|&i| may(i)).nth(1).is_none() {
            *self = Waiting { spot: true, ..Waiting::default() };
            return None;
        }
        // A battle opens only on a view with the foe whole.
        let spot = self.spot;
        let opens = |i: usize| may(i) && !(spot && clips[i].hides_foe);
        let first = || clips.iter().position(|c| c.name == FIRST).filter(|&i| opens(i)).or_else(|| (0..clips.len()).find(|&i| opens(i) && !clips[i].cuts_head));
        let mut now = match self.now {
            Some(i) if may(i) => i,
            _ => {
                self.t = 0.;
                first()?
            }
        };
        self.now = Some(now);
        self.t += dt.max(0.);
        let long = |c: &Clip| c.position.len() as f32 / c.fps;
        // (One clip a call at the most: a long pause is not played through.)
        if self.t >= long(&clips[now]) {
            self.t = (self.t - long(&clips[now])).min(dt.max(0.)).min(0.1);
            now = after(clips, ok, now).or((!self.spot).then_some(now))?;
            self.now = Some(now);
        }
        Some(at(&clips[now], self.t * clips[now].fps))
    }
}

#[cfg(test)]
mod tests {
    /// TELEPORT and SELF-DESTRUCT in Let's Go: the camera goes round the player's Pokemon on its RIGHT, starting behind it, where
    /// their camera file runs on the other side; the view is mirrored for that side.
    #[test]
    fn a_moves_view_of_the_players_pokemon_passes_on_its_right() {
        use super::*;
        let clip = Clip { position: vec![[0., 1.1, -4.9], [3.8, 1.1, 0.]], rotation: vec![[0., 1., 0., 0.], [0., 0.7071068, 0., 0.7071068]], ..Default::default() };
        let own = Battler { at: [0., 0., 1.6], yaw: std::f32::consts::PI, height: 1., own: true, trainer: false, stands: true };
        let seen = carry(&mirrored(&clip), &own);
        let (behind, side) = (at(&seen, 0.), at(&seen, 1.));
        assert!(behind.eye[2] > 1.6 + 4. && behind.forward[2] < -0.9, "it starts behind, looking the way the Pokemon looks: {behind:?}");
        // (facing -Z, the Pokemon's right is +X)
        assert!(side.eye[0] > 3. && side.forward[0] < -0.9, "on its right, looking at it: {side:?}");
    }

    #[test]
    fn a_waiting_clip_never_puts_the_eye_under_the_floor() {
        let low = Pose { eye: [-1.86, -0.021, 0.73], forward: [0.8, 0.15, 0.58], fov: 0.8 };
        let long = low.forward.iter().map(|v| v * v).sum::<f32>().sqrt();
        let low = Pose { forward: low.forward.map(|v| v / long), ..low };
        let up = off_the_floor(low, 8.);
        assert!(up.eye[1] >= OVER_FLOOR, "the eye at {}", up.eye[1]);
        assert_eq!((up.eye[0], up.eye[2], up.fov), (low.eye[0], low.eye[2], low.fov));
        let aim: [f32; 3] = std::array::from_fn(|a| low.eye[a] + low.forward[a] * 8.);
        let far = (0..3).map(|a| (aim[a] - up.eye[a]).powi(2)).sum::<f32>().sqrt();
        assert!((0..3).all(|a| (up.eye[a] + up.forward[a] * far - aim[a]).abs() < 0.001), "still aimed at {aim:?}: {up:?}");
        let high = Pose { eye: [0., 1.2, 3.], ..low };
        assert_eq!(off_the_floor(high, 8.), high);
    }

    /// Between two frames of a clip the camera has turned part of the way, as it has moved part of the way: 30 degrees between
    /// two frames is 15 half-way, by the shorter arc whichever sign the file's quaternion has.
    #[test]
    fn a_turn_between_two_frames_is_blended_as_the_place_is() {
        let half = 15f32.to_radians();
        let turned_30 = [0., half.sin(), 0., half.cos()];
        for second in [turned_30, turned_30.map(|v| -v)] {
            let clip = Clip { name: "w".into(), fps: 30., fov: Lens::One(0.8), position: vec![[0., 1., 9.], [0., 1., 9.]], rotation: vec![[0., 0., 0., 1.], second], ..Clip::default() };
            let forward = at(&clip, 0.5).forward;
            let want = [-half.sin(), 0., -half.cos()];
            let off = (0..3).map(|a| forward[a] * want[a]).sum::<f32>().min(1.).acos().to_degrees();
            assert!(off < 0.1, "{off} degrees off: {forward:?}");
        }
    }

    /// A Gym's arena has walls: a clip whose camera stands behind one shows the wall and none of the fight, however well its lens
    /// would hold the Pokemon (MISTY's Gym at the choice of a move). Such a clip is not played.
    #[test]
    fn a_clip_whose_camera_stands_behind_a_wall_is_not_played() {
        let safe = Safe { aspect: 16. / 9., bottom: 0.74, cards: [(0., 0.3, 0.2), (0.7, 1., 0.2)] };
        let clip = Clip { name: "w".into(), fps: 1., fov: Lens::One(0.8), position: vec![[0., 1., 9.]], rotation: vec![[0., 0., 0., 1.]], ..Clip::default() };
        let pokemon = |z: f32, own: bool| Battler { at: [if own { 1.5 } else { 0. }, 0., z], yaw: 0., height: 0.8, own, trainer: false, stands: true };
        let both = [pokemon(1.6, true), pokemon(-2.2, false)];
        assert_eq!(fitted(std::slice::from_ref(&clip), &both, safe, &[]).1, [true], "in the open it plays");
        let wall = [[[-10., 0., 5.], [10., 0., 5.], [10., 4., 5.]], [[-10., 0., 5.], [10., 4., 5.], [-10., 4., 5.]]];
        assert_eq!(fitted(&[clip], &both, safe, &wall).1, [false]);
    }

    use super::*;

    fn made_up() -> Vec<Clip> {
        let clip = |name: &str, avoid: &[&str], x: f32| {
            format!(
                r#"{{"name":"{name}","fps":2,"avoid":{avoid:?},"fov":[0.4,0.6],"position":[[{x},1,9],[{},1,9]],"rotation":[[0,0,0,1],[0,0,0,1]]}}"#,
                x + 2.
            )
        };
        let clips = [clip("w_f_default", &["w_f_default", "w_f_101"], 0.), clip("w_f_101", &["w_f_101"], 10.), clip("w_f_102", &["w_f_102"], 20.)];
        parse(&format!(r#"{{"format":1,"clips":[{}]}}"#, clips.join(",")))
    }

    /// `secs` of battle in frames of a twentieth: the answer's own frame, then the waiting clip beside it. The last pose.
    fn run(answer: &mut crate::battle_camera::Answer, wait: &mut Waiting, clips: &[Clip], secs: f32) -> Option<Pose> {
        let mut last = None;
        for _ in 0..(secs * 20.).round() as usize {
            answer.frame(0.05, 10., 40., |_| true);
            last = wait.beside(answer.closer_on(), clips, &[true; 3], 0.05);
        }
        last
    }

    #[test]
    fn a_waiting_clip_goes_on_over_a_lean() {
        let (clips, mut answer, mut wait) = (made_up(), crate::battle_camera::Answer::default(), Waiting::default());
        run(&mut answer, &mut wait, &clips, 0.25);
        answer.cue(crate::battle_camera::Cue::Acts { foe: true });
        let pose = run(&mut answer, &mut wait, &clips, 0.25).expect("the clip plays on");
        assert!((pose.eye[0] - 2.).abs() < 0.01 || (pose.eye[0] - 1.).abs() < 0.01, "half a second into the first clip: {:?}", pose.eye);
    }

    // (The default clip is asked for by its name: the clips are in the order of their names, so its place is not the first.)
    #[test]
    fn a_faint_takes_the_camera_from_a_waiting_clip_which_then_starts_again() {
        let (clips, mut answer, mut wait) = (made_up(), crate::battle_camera::Answer::default(), Waiting::default());
        run(&mut answer, &mut wait, &clips, 0.5);
        answer.cue(crate::battle_camera::Cue::Falls);
        assert!(run(&mut answer, &mut wait, &clips, 0.25).is_none(), "the faint's closer view has the camera");
        assert!(run(&mut answer, &mut wait, &clips, 1.5).is_none(), "and keeps it while it eases back");
        run(&mut answer, &mut wait, &clips, 3.);
        assert!(!answer.closer_on());
        answer.cue(crate::battle_camera::Cue::Falls);
        run(&mut answer, &mut wait, &clips, 0.25);
        answer.cue(crate::battle_camera::Cue::Menu);
        let pose = (0..60).find_map(|_| run(&mut answer, &mut wait, &clips, 0.05)).expect("the clip comes back");
        assert!(pose.eye[0] < 0.5 && wait.now.map(|i| clips[i].name.as_str()) == Some(FIRST), "from its own start: {:?}", pose.eye);
    }

    #[test]
    fn a_catch_takes_the_camera_from_a_waiting_clip_which_then_starts_again() {
        let (clips, mut answer, mut wait) = (made_up(), crate::battle_camera::Answer::default(), Waiting::default());
        run(&mut answer, &mut wait, &clips, 0.5);
        answer.cue(crate::battle_camera::Cue::Caught);
        assert!(run(&mut answer, &mut wait, &clips, 0.25).is_none());
        answer.cue(crate::battle_camera::Cue::Menu);
        let pose = (0..60).find_map(|_| run(&mut answer, &mut wait, &clips, 0.05)).expect("the clip comes back");
        assert!(pose.eye[0] < 0.5 && wait.now.map(|i| clips[i].name.as_str()) == Some(FIRST), "{:?}", pose.eye);
    }

    #[test]
    fn the_default_clip_comes_first_and_slides_while_its_lens_opens() {
        let clips = made_up();
        let mut w = Waiting::default();
        let start = w.pose(&clips, &[true; 3], 0.).unwrap();
        assert_eq!(start, Pose { eye: [0., 1., 9.], forward: [0., 0., -1.], fov: 0.4 });
        let half = w.pose(&clips, &[true; 3], 0.25).unwrap();
        assert!((half.eye[0] - 1.).abs() < 1e-5 && (half.fov - 0.5).abs() < 1e-5, "{half:?}");
    }

    #[test]
    fn a_clip_is_followed_by_the_next_that_may_follow_it() {
        let clips = made_up();
        let mut w = Waiting::default();
        // Two frames at two a second: a second a clip. 101 may not follow the default, so 102 does.
        assert_eq!(w.pose(&clips, &[true; 3], 0.).unwrap().eye[0], 0.);
        assert_eq!(w.pose(&clips, &[true; 3], 1.).unwrap().eye[0], 20.);
        // Then in turn, by name: after 102 the default, after it 102 again.
        assert_eq!(w.pose(&clips, &[true; 3], 1.).unwrap().eye[0], 0.);
    }

    #[test]
    fn the_clips_lens_gives_way_to_the_games_own_as_the_view_leaves_it() {
        assert_eq!(lens(None, 0.7, 0.), 0.7);
        assert_eq!([lens(Some(0.3), 0.7, 0.), lens(Some(0.3), 0.7, 0.5), lens(Some(0.3), 0.7, 1.), lens(Some(0.3), 0.7, 2.)], [0.3, 0.5, 0.7, 0.7]);
    }

    #[test]
    fn a_clip_is_played_only_if_it_keeps_every_battler_in_view_for_its_whole_slide() {
        let safe = Safe { aspect: 16. / 9., bottom: 0.74, cards: [(0., 0.3, 0.2), (0.7, 1., 0.2)] };
        // The camera stands at (0, 1, 9) looking straight ahead, a lens of 0.6 radians: at the middle plane the picture is 5.6 m high.
        let still = |x: f32, y: f32| Clip { name: "w".into(), fps: 1., avoid: vec![], fov: Lens::One(0.6), position: vec![[0., y, 9.], [x, y, 9.]], rotation: vec![[0., 0., 0., 1.]; 2], ..Clip::default() };
        let both = [([0., 0., 1.6], 0.9), ([0., 0., -2.2], 0.9)];
        assert!(keeps(&still(0., 1.), &both, safe));
        assert!(!keeps(&still(20., 1.), &both, safe), "it slides off them");
        assert!(!keeps(&still(0., 3.), &both, safe), "the camera so high that the near one is behind the text box");
        // (The cards end a fifth down the picture: one has to stand this high to be under one. It stood at 1.5 m, a third down, and was not.)
        assert!(!keeps(&still(0., 1.), &[([-3.5, 2.4, 0.], 0.9)], safe), "one under the left column of cards");
        assert!(keeps(&still(0., 1.), &[([0., 2.4, 0.], 0.9)], safe), "as high between the cards it is in view");
        assert!(!keeps(&still(0., 1.), &[([0., 0., 20.], 0.9)], safe), "one behind the camera");
    }

    #[test]
    fn only_the_clips_that_keep_them_are_played_and_none_leaves_the_games_own_view() {
        let clips = made_up();
        // By name: 101, 102, the default. Without the default the battle starts on the first that may be played.
        let mut w = Waiting { spot: true, ..Waiting::default() };
        // (BUG-5e1a7ba0: one clip alone played after itself, the view snapping back every few seconds; the arc plays instead.)
        assert_eq!((w.pose(&clips, &[false, true, false], 0.), w.pose(&clips, &[false, true, false], 1.)), (None, None));
        // Two that may not follow each other still take turns when there is no third.
        let mut w = Waiting::default();
        assert_eq!(w.pose(&clips, &[true, false, true], 0.).unwrap().eye[0], 0.);
        assert_eq!(w.pose(&clips, &[true, false, true], 1.).unwrap().eye[0], 10.);
        assert_eq!(Waiting::default().pose(&clips, &[false; 3], 0.), None);
    }

    #[test]
    fn a_clip_by_a_pokemon_or_a_trainer_is_carried_to_its_place_and_need_keep_only_that_one() {
        let safe = Safe { aspect: 16. / 9., bottom: 0.74, cards: [(0., 0.3, 0.2), (0.7, 1., 0.2)] };
        // Three metres straight in front of the one it is by, level with its middle.
        let by = |subject: u32| Clip { name: "w".into(), fps: 1., fov: Lens::One(0.8), position: vec![[0., 0., 3.]], rotation: vec![[0., 0., 0., 1.]], subject, anchor: 2, size: [1., 1., 1.5, 2.], ..Clip::default() };
        let pi = std::f32::consts::PI;
        let pokemon = |z: f32, yaw: f32, height: f32, own: bool| Battler { at: [if own { 1.5 } else { 0. }, 0., z], yaw, height, own, trainer: false, stands: true };
        let both = [pokemon(1.6, pi, 0.8, true), pokemon(-2.2, 0., 0.8, false)];
        // The foe faces +z: the clip's place is beyond it by as much, at its middle.
        let (clips, ok) = fitted(&[by(3)], &both, safe, &[]);
        assert_eq!(ok, [true]);
        assert!((clips[0].position[0][1] - 0.4).abs() < 1e-5 && (clips[0].position[0][2] - 0.8).abs() < 1e-5, "{:?}", clips[0].position);
        // The player's faces -z: the same clip stands on the other side of it, turned about.
        let (clips, ok) = fitted(&[by(1)], &both, safe, &[]);
        assert_eq!(ok, [true], "the other one need not be in the picture");
        assert!((clips[0].position[0][2] - (1.6 - 3.)).abs() < 1e-5, "{:?}", clips[0].position);
        let ahead = turned(clips[0].rotation[0], [0., 0., -1.]);
        assert!((ahead[2] - 1.).abs() < 1e-5, "{ahead:?}");
        // A big one is seen from farther off: the third size's number.
        let (clips, _) = fitted(&[by(3)], &[pokemon(-2.2, 0., 1.2, false)], safe, &[]);
        assert!((clips[0].position[0][2] - (-2.2 + 4.5)).abs() < 1e-5, "{:?}", clips[0].position);
        // A trainer's clip with no such trainer is not played; either side's takes the foe's first.
        assert_eq!(fitted(&[by(4)], &both, safe, &[]).1, [false]);
        let (clips, ok) = fitted(&[by(5)], &both, safe, &[]);
        assert!(ok[0] && (clips[0].position[0][2] - 0.8).abs() < 1e-5);
        // An arena clip stays where it is and must keep every Pokemon.
        let mut arena = by(0);
        arena.position = vec![[0., 1., 9.]];
        let (clips, ok) = fitted(&[arena], &both, safe, &[]);
        assert_eq!((clips[0].position[0], ok[0]), ([0., 1., 9.], true));
    }

    /// BUG-5e1a7b8f: a Pokemon's own waiting clip that came close filled the picture with its face.
    #[test]
    fn a_pokemons_own_clip_stands_back_until_its_head_is_in() {
        let safe = Safe { aspect: 16. / 9., bottom: 0.74, cards: [(0., 0.3, 0.2), (0.7, 1., 0.2)] };
        let by = Clip { name: "w".into(), fps: 1., fov: Lens::One(0.8), position: vec![[0., 0., 3.]], rotation: vec![[0., 0., 0., 1.]], subject: 3, anchor: 2, size: [1.; 4], ..Clip::default() };
        let tall = Battler { at: [0., 0., -2.2], yaw: 0., height: 3., own: false, trainer: false, stands: true };
        let (clips, ok) = fitted(&[by], &[tall], safe, &[]);
        assert_eq!(ok, [true]);
        assert!(keeps(&clips[0], &[(tall.at, tall.height)], safe) && !clips[0].cuts_head, "{:?}", clips[0].position);
        assert!(clips[0].position[0][2] > -2.2 + 3.5, "stood back along its own line of sight: {:?}", clips[0].position);
    }

    /// BUG-5e1a7b8f: a clip told about RED showed ONIX before him with its head over the picture's top.
    #[test]
    fn a_trainers_clip_never_cuts_a_pokemons_head() {
        let safe = Safe { aspect: 16. / 9., bottom: 0.74, cards: [(0., 0.3, 0.2), (0.7, 1., 0.2)] };
        let by = Clip { name: "w".into(), fps: 1., fov: Lens::One(0.8), position: vec![[0., 1., 4.]], rotation: vec![[0., 0., 0., 1.]], subject: 2, anchor: 0, size: [1.; 4], ..Clip::default() };
        let red = Battler { at: [0.8, 0., -1.], yaw: 0., height: 1.6, own: true, trainer: true, stands: true };
        let foe = |height| Battler { at: [-0.8, 0., 0.], yaw: 0., height, own: false, trainer: false, stands: true };
        assert_eq!(fitted(&[by.clone()], &[red, foe(1.5)], safe, &[]).1, [true]);
        assert_eq!(fitted(&[by], &[red, foe(8.8)], safe, &[]).1, [false]);
    }

    #[test]
    fn a_catchs_camera_stands_on_the_balls_spot_on_the_side_of_the_players_camera() {
        // Made up: 1.4 m in front of the spot and 0.2 up, looking back at it.
        let clip = &parse_views(r#"{"format":1,"clips":[],"views":[{"name":"catch_rock1","fps":60,"avoid":[],"fov":0.5,"position":[[0,0.2,1.4],[0,0.2,1.0]],"rotation":[[0,0,0,1],[0,0,0,1]]}]}"#)[0];
        let near = |a: [f32; 3], b: [f32; 3]| (0..3).all(|i| (a[i] - b[i]).abs() < 1e-5);
        let pose = at_ball(clip, 0., [3., 1., 5.], [0., 0., 2.]);
        assert!(near(pose.eye, [3., 1.2, 6.4]) && near(pose.forward, [0., 0., -1.]) && pose.fov == 0.5, "{pose:?}");
        // The player's camera off to +x: the clip is turned a quarter about the spot (the height of `toward` does not count).
        let pose = at_ball(clip, 0., [3., 1., 5.], [4., 9., 0.]);
        assert!(near(pose.eye, [4.4, 1.2, 5.]) && near(pose.forward, [-1., 0., 0.]), "{pose:?}");
        assert!((at_ball(clip, 1., [3., 1., 5.], [0., 0., 1.]).eye[2] - 6.).abs() < 1e-5);
    }

    #[test]
    fn a_send_outs_track_is_picked_by_side_and_shape_and_meets_our_ball() {
        assert_eq!([send_out_name(0, 0.3), send_out_name(0, 0.9), send_out_name(0, 1.5), send_out_name(0, 2.1)], ["out_ours_SS", "out_ours_SM", "out_ours_MM", "out_ours_L"]);
        assert_eq!([send_out_name(1, 2.), send_out_name(2, 2.), send_out_name(3, 2.)], ["out_theirs", "out_ours_2", "out_theirs_2"]);
        assert!(legend("Snorlax") && legend("MEWTWO") && legend("Zapdos") && !legend("Pidgey"));
        let track = &parse_views(r#"{"format":1,"clips":[],"views":[{"name":"out_theirs","fps":60,"avoid":[],"fov":[0.4,0.4,0.4],"position":[[0,0,0],[1,0,0],[2,0,0]],
            "rotation":[[0,0,0,1],[0,0,0,1],[0,0,0,1]],"throw":60,"appear":120}]}"#)[0];
        // Thrown half a second in, open at one second: the track's frames 60 and 120 are there, then it runs on at its own pace.
        assert_eq!([0., 0.25, 0.5, 0.75, 1., 1.5].map(|t| send_out_frame(track, t, 0.5, 1.)), [0., 30., 60., 90., 120., 150.]);
        assert_eq!((at(track, 0.5).eye[0], at(track, 1.).eye[0], at(track, 90.).eye[0]), (0.5, 1., 2.), "held on its last frame");
        // A track with no such moments runs at its own pace from the start.
        let plain = Clip { fps: 60., position: track.position.clone(), rotation: track.rotation.clone(), ..Clip::default() };
        assert_eq!(send_out_frame(&plain, 0.5, 0.5, 1.), 30.);
    }

    /// How far down the picture a point is seen: 0 its top, 1 its bottom (the camera is level from side to side).
    fn down(p: Pose, at: [f32; 3]) -> f32 {
        let f = p.forward;
        let up = [-f[1] * f[0], 1. - f[1] * f[1], -f[1] * f[2]].map(|v| v / (1. - f[1] * f[1]).sqrt());
        let rel: [f32; 3] = std::array::from_fn(|a| at[a] - p.eye[a]);
        let along = |v: [f32; 3]| (0..3).map(|a| rel[a] * v[a]).sum::<f32>();
        0.5 - along(up) / along(f) / (p.fov / 2.).tan() / 2.
    }

    /// BUG-5e1a7b81: the legendaries' camera stands at one distance for every Pokemon, so a tall one's face was above the picture.
    /// A small one's picture is as it was.
    #[test]
    fn the_legend_camera_keeps_a_tall_pokemons_head_in_the_picture() {
        let legend = Clip { name: "legend".into(), fps: 60., fov: Lens::One(0.5), position: vec![[0., 0., 3.5]], rotation: vec![[0., 0., 0., 1.]], anchor: 2, ..Clip::default() };
        for height in [2_f32, 3.5] {
            let foe = Battler { at: [0., 0., -2.2], yaw: 0., height, own: false, trainer: false, stands: true };
            let pose = holds_head(at(&carry(&legend, &foe), 0.), foe.at, height);
            let top = down(pose, [0., height, -2.2]);
            assert!(top >= 0., "a Pokemon of {height} m: its head {top} of a picture from the top");
            assert!(down(pose, [0., height / 2., -2.2]) < 0.74, "and its middle above the text box");
        }
        let small = Battler { at: [0., 0., -2.2], yaw: 0., height: 0.7, own: false, trainer: false, stands: true };
        let was = at(&carry(&legend, &small), 0.);
        assert_eq!(holds_head(was, small.at, small.height), was, "a small one is seen as before");
    }

    /// BUG-5e1a7b81, every kind: the clip a battle starts on never shows the foe with its head cut (the models' heights run to under
    /// 3.7 m). It is an arena clip, so it plays only where both are SEEN (D-2023): a head that would stand under the foe's card
    /// (2.1 m here) leaves the opening to the game's own view.
    #[test]
    fn a_battle_starts_on_the_default_clip_with_every_height_of_head_in_the_picture() {
        let safe = Safe { aspect: 16. / 9., bottom: 0.74, cards: [(0., 0.3, 0.2), (0.7, 1., 0.2)] };
        let first = Clip { name: FIRST.into(), fps: 1., fov: Lens::One(0.36), position: vec![[1., 0.8, 9.]], rotation: vec![[0., 0., 0., 1.]], ..Clip::default() };
        for tenths in 1..=37 {
            let height = tenths as f32 / 10.;
            let pokemon = |z: f32, height: f32, own: bool| Battler { at: [if own { 2.2 } else { 0. }, 0., z], yaw: 0., height, own, trainer: false, stands: true };
            // (the own one far enough from the eye for its feet to stand over the text box: it is asked too, D-2023)
            let both = [pokemon(-0.5, 1., true), pokemon(-2.2, height, false)];
            let (clips, ok) = fitted(std::slice::from_ref(&first), &both, safe, &[]);
            if ok[0] {
                let top = down(at(&clips[0], 0.), [0., height, -2.2]);
                assert!(top >= 0., "a foe of {height} m: its head {top} of a picture from the top");
            }
            if tenths <= 20 {
                assert_eq!(ok, [true], "a foe of {height} m");
                assert_eq!(clips[0].position, first.position, "a foe of {height} m is seen as before");
            }
            if tenths == 21 {
                assert_eq!(ok, [false], "a foe of {height} m: its head would stand under its card");
            }
        }
    }

    /// BUG-5e1a7b81: where the default clip cannot play, a clip by one Pokemon may open the battle, and it may come close. Let's Go's close
    /// view stays for every kind whose head is in it; only one it would cut leaves it, for the game's own view.
    #[test]
    fn only_a_kind_whose_head_would_be_cut_leaves_the_close_opening() {
        let safe = Safe { aspect: 16. / 9., bottom: 0.74, cards: [(0., 0.3, 0.2), (0.7, 1., 0.2)] };
        let first = Clip { name: FIRST.into(), fps: 1., fov: Lens::One(0.8), position: vec![[0., 1., 9.]], rotation: vec![[0., 0., 0., 1.]], ..Clip::default() };
        let close = Clip { name: "w_p_301".into(), position: vec![[0., 0., 3.]], subject: 3, anchor: 2, size: [1.; 4], ..first.clone() };
        let wall = [[[-10., 0., 5.], [10., 0., 5.], [10., 4., 5.]], [[-10., 0., 5.], [10., 4., 5.], [-10., 4., 5.]]];
        for (height, stays) in [(0.5, true), (1.2, true), (3.5, false)] {
            let pokemon = |z: f32, height: f32, own: bool| Battler { at: [if own { 2.2 } else { 0. }, 0., z], yaw: 0., height, own, trainer: false, stands: true };
            let foe = pokemon(-2.2, height, false);
            // (two close clips: one alone is never played, BUG-5e1a7ba0)
            let other = Clip { name: "w_p_302".into(), ..close.clone() };
            let (clips, ok) = fitted(&[first.clone(), close.clone(), other], &[pokemon(1.6, 0.8, true), foe], safe, &wall);
            assert_eq!(ok, [false, true, true], "a foe of {height} m: the wall hides the default");
            let opening = Waiting::default().pose(&clips, &ok, 0.);
            let plain = at(&carry(&close, &foe), 0.);
            if stays {
                assert_eq!(opening, Some(plain), "a foe of {height} m");
            } else {
                // (a tall kind's close clip was left out for its cut head; a Pokemon's own clip now stands back until the head is in)
                let back = opening.expect("the clip stood back opens");
                assert!(back.eye[2] > plain.eye[2], "farther back than the plain clip: {:?}", back.eye);
                assert!(!clips[1].cuts_head && keeps(&clips[1], &[(foe.at, foe.height)], safe), "a foe of {height} m: its head is in");
            }
        }
    }

    /// BUG-5e1a7ba0 (Route 1 on the spot): the one clip allowed was told from the player's own Pokemon; "Wild RATICATE appeared!"
    /// stood over an empty lawn.
    #[test]
    fn a_battle_opens_only_on_a_view_with_the_foe_whole() {
        let safe = Safe { aspect: 16. / 9., bottom: 0.74, cards: [(0., 0.3, 0.2), (0.7, 1., 0.2)] };
        let pokemon = |z: f32, own: bool| Battler { at: [if own { 1.5 } else { 0. }, 0., z], yaw: 0., height: 0.8, own, trainer: false, stands: true };
        let both = [pokemon(1.6, true), pokemon(-2.2, false)];
        // Two clips by the player's own, three metres from it and turned away from the foe; one of the arena that holds both.
        let own = |name: &str| Clip { name: name.into(), fps: 1., fov: Lens::One(0.8), position: vec![[0., 0., -3.]], rotation: vec![[0., 1., 0., 0.]], subject: 1, anchor: 2, size: [1.; 4], ..Clip::default() };
        let wide = Clip { name: "w_f_101".into(), fps: 1., fov: Lens::One(0.8), position: vec![[0., 1., 9.]], rotation: vec![[0., 0., 0., 1.]], ..Clip::default() };
        let (clips, ok) = fitted(&[own("w_p_101"), own("w_p_102")], &both, safe, &[]);
        assert_eq!((ok.clone(), clips.iter().map(|c| c.hides_foe).collect::<Vec<_>>()), (vec![true, true], vec![true, true]));
        assert_eq!(Waiting { spot: true, ..Waiting::default() }.pose(&clips, &ok, 0.), None, "no view with the foe: the arc opens the battle");
        let (clips, ok) = fitted(&[own("w_p_101"), wide], &both, safe, &[]);
        assert_eq!(Waiting { spot: true, ..Waiting::default() }.pose(&clips, &ok, 0.), Some(at(&clips[1], 0.)), "the one with the foe in it");
    }

    #[test]
    fn a_waiting_clip_never_follows_itself() {
        let clips = made_up();
        for now in 0..3 {
            let alone: Vec<bool> = (0..3).map(|i| i == now).collect();
            assert_eq!(after(&clips, &alone, now), None, "{now} alone");
            assert_ne!(after(&clips, &[true; 3], now), Some(now));
        }
    }

    #[test]
    fn with_one_clip_allowed_the_arc_plays() {
        let clips = made_up();
        let mut w = Waiting { spot: true, ..Waiting::default() };
        assert_eq!([0., 0.5, 3.].map(|dt| w.pose(&clips, &[false, false, true], dt)), [None; 3]);
        assert_eq!(w.now, None);
    }

    /// Without the switch the arena's waiting view is as it was: one clip alone plays again, and a battle may open on a view
    /// that hides the foe.
    #[test]
    fn the_arena_s_waiting_view_is_as_it_was() {
        let clips = made_up();
        let mut w = Waiting::default();
        let first = w.pose(&clips, &[false, true, false], 0.);
        assert!(first.is_some() && w.pose(&clips, &[false, true, false], 1.) == first, "the one clip allowed, again");
        let hiding: Vec<Clip> = clips.iter().cloned().map(|c| Clip { hides_foe: true, ..c }).collect();
        assert!(Waiting::default().pose(&hiding, &[true; 3], 0.).is_some(), "and it opens the battle");
    }

    #[test]
    fn no_table_no_clip() {
        assert_eq!(Waiting::default().pose(&parse(""), &[], 0.), None);
        assert_eq!(Waiting::default().pose(&parse(r#"{"clips":[{"name":"w_f_1","fps":0,"avoid":[],"fov":0.4,"position":[],"rotation":[]}]}"#), &[], 0.), None);
    }

    /// A made-up clip of one frame: from `from`, its lens `fov`, looking at `at`.
    fn one_frame(subject: u32, from: [f32; 3], at: [f32; 3], fov: f32) -> super::Clip {
        let d: [f32; 3] = std::array::from_fn(|a| at[a] - from[a]);
        let (yaw, pitch) = ((-d[0]).atan2(-d[2]), d[1].atan2((d[0] * d[0] + d[2] * d[2]).sqrt()));
        let ((sy, cy), (sp, cp)) = ((yaw / 2.).sin_cos(), (pitch / 2.).sin_cos());
        super::Clip { name: "made-up".into(), fps: 30., subject, fov: super::Lens::One(fov), position: vec![from], rotation: vec![[cy * sp, sy * cp, -sy * sp, cy * cp]], ..Default::default() }
    }

    fn safe_open() -> super::Safe {
        super::Safe { aspect: 16. / 9., bottom: 0.649, cards: [(0., 0.3, 0.17), (0.7, 1., 0.17)] }
    }

    /// Design 12-28 test 6: a 0.3 m own in its ball and a 2 m foe: no clip told from the own spot may play, nor an arena clip.
    #[test]
    fn no_waiting_view_is_told_from_one_who_does_not_stand() {
        use super::{fitted, Battler};
        let own = Battler { at: [0., 0., 1.6], yaw: std::f32::consts::PI, height: 0.3, own: true, trainer: false, stands: false };
        let foe = Battler { at: [0., 0., -3.8], yaw: 0., height: 2., own: false, trainer: false, stands: true };
        // (subject 1: a Pokemon of the player's side; carried to it, the camera stands 4 m before it and looks at it)
        let from_own = one_frame(1, [0., 1.2, -4.], [0., 0.15, 0.], 0.6);
        let arena = one_frame(0, [6., 2., 8.], [0., 0.8, -1.5], 0.7);
        assert_eq!(fitted(&[from_own, arena], &[own, foe], safe_open(), &[]).1, [false, false]);
    }

    /// Design 12-28 test 8: a clip with its Pokemon's middle 0.02 across, and one from behind the big one at the small one.
    #[test]
    fn a_clip_with_its_pokemon_at_the_edge_or_behind_another_is_not_played() {
        use super::{fitted, Battler};
        let own = Battler { at: [0., 0., 1.6], yaw: 0., height: 2., own: true, trainer: false, stands: true };
        let foe = Battler { at: [0., 0., -3.8], yaw: 0., height: 0.3, own: false, trainer: false, stands: true };
        // (subject 3: the foe's; its places are told from its middle)
        // At the edge: it looks past the foe by the angle that leaves its middle 0.02 across.
        let half = (0.3f32).tan() * 16. / 9.;
        let aside = (0.96 * half).atan();
        let at_edge = one_frame(3, [0., 0.6, 4.], [4. * aside.tan(), 0.6, 0.], 0.6);
        // From behind the own one (5.4 m farther than the foe), at the foe: the own one stands across.
        let behind = one_frame(3, [0., 0.6, 8.], [0., 0., 0.], 0.6);
        assert_eq!(fitted(&[at_edge, behind], &[own, foe], safe_open(), &[]).1, [false, false]);
    }
}

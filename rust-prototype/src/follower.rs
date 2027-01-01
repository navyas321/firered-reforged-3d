//! A Pokemon that follows you (design POKEMON-follower-summary-and-moves.md section 4, FP-1 to FP-15; owner 2026-11-29: "add a design
//! for a follower pokemon. You can choose which one follows from this menu."). Everything here is the rule, with no window: who follows
//! (`choose`, `who`), where it walks (`Trail`: one tile behind the player along the way he went, so it is never in a wall and never
//! blocks anything, because it is no obstacle to the game at all), when it is put away (`hidden`, one table) and what it says (`talk_line`).
//! The field draws it (follow_field.rs, models.rs `Role::Follower`) with Let's Go's own walking clips and model size.
use crate::core::Pokemon;
use crate::gait;

/// How far behind the player it walks, in tiles of the path he took (FP-3: "a step behind you along the way you went").
pub const GAP: f32 = 1.0;
/// The clear space kept between the follower's body and RED's, tiles.
pub const CLEAR: f32 = 0.1;

/// How far behind the player a follower of this size walks, in tiles of his path: RED's radius, the follower's own bounding radius (the larger of
/// its turning envelope, when the import wrote one, and half the longer floor side of its box: it must clear RED while turning, not only along
/// the walk) and a small clear space, never nearer than `GAP`. Every kind by its own mesh, no list of the big ones.
pub fn gap_for(size: [f32; 3], envelope: Option<f32>) -> f32 {
    let half = size[0].max(size[2]) / 2.;
    let radius = envelope.unwrap_or(0.).max(half);
    (crate::free::RADIUS + radius + CLEAR).max(GAP)
}

/// A step of the head larger than this between two looks, with no map seam crossed, is a warp: the trail starts again there.
const RESET: f32 = 3.0;
/// Two path points closer than this are one (the head moves a little each frame; the path keeps a point every so often).
const STEP: f32 = 0.05;
/// A doorway is two tiles high: a Pokemon whose model is taller goes into its ball indoors (FP-6).
pub const DOORWAY: f32 = 2.0;
/// How high a follower that hops (no walking clip) lifts at the middle of each tile.
pub const HOP: f32 = 0.18;

/// How fast the drawn Pokemon turns to a new heading, radians a second (about a quarter turn in a tenth of a second): Let's Go's partner swings
/// round a corner, it does not flip.
pub const TURN_RATE: f32 = 16.;
/// The walking clip stays on this long (seconds) after the last movement, so the half-beat between two of the player's steps does not flip it to
/// standing and back.
pub const STOP_HOLD: f32 = 0.12;

/// `cur` turned toward `target` (both unit vectors, x then z) by at most `TURN_RATE * dt` radians the short way round.
pub fn ease_facing(cur: [f32; 2], target: [f32; 2], dt: f32) -> [f32; 2] {
    let (a, b) = (cur[1].atan2(cur[0]), target[1].atan2(target[0]));
    let mut d = (b - a) % std::f32::consts::TAU;
    if d > std::f32::consts::PI {
        d -= std::f32::consts::TAU;
    } else if d < -std::f32::consts::PI {
        d += std::f32::consts::TAU;
    }
    let step = (TURN_RATE * dt.max(0.)).min(d.abs()) * d.signum();
    let n = a + step;
    [n.cos(), n.sin()]
}

/// One frame of smooth following, the one answer `follow_field::observe` draws by: the heading shown (eased toward `face`, the trail's, and
/// shown whole after a warp: `gone` 0, or no heading yet), how long the trail has been still, and whether the walking clip is on (it holds
/// for STOP_HOLD after the last movement, while the trail is still on the map).
pub fn smooth(shown: Option<[f32; 2]>, still_for: f32, face: [f32; 2], trail_moving: bool, gone: f32, dt: f32) -> ([f32; 2], f32, bool) {
    let shown = match shown {
        Some(s) if gone != 0. => ease_facing(s, face, dt),
        _ => face,
    };
    let still_for = if trail_moving { 0. } else { still_for + dt.max(0.) };
    (shown, still_for, trail_moving || (still_for < STOP_HOLD && gone > 0.))
}

/// One point of the path the player walked, with how much of its way the piece arriving at it counts for (1 for a walk, one half for
/// a ledge jump: its two tiles are one of the way, so the follower stands where RED took off when he lands, and jumps after him).
#[derive(Clone, Copy, Debug)]
struct Point {
    at: [f32; 2],
    weight: f32,
}

/// The way the player went, and where the Pokemon behind him is on it.
#[derive(Clone, Debug)]
pub struct Trail {
    map: String,
    points: Vec<Point>,
    /// Where the follower stands now, its heading, how high a jump lifts it, and the way it has gone in all (for a hop's rhythm).
    at: [f32; 2],
    facing: [f32; 2],
    lift: f32,
    gone: f32,
    moved: bool,
    /// How far behind the head it walks, tiles of the way (`gap_for` the kind's size; `GAP` until it is known).
    gap: f32,
    /// He is coming back to it: it stands (BUG-5e1a7c9b) until he is its whole gap from it again.
    waits: bool,
}

impl Default for Trail {
    fn default() -> Self {
        Self { map: String::new(), points: Vec::new(), at: [0.; 2], facing: [0., 1.], lift: 0., gone: 0., moved: false, gap: GAP, waits: false }
    }
}

fn gap_between(a: [f32; 2], b: [f32; 2]) -> f32 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}

impl Trail {
    /// How far behind the player the Pokemon walks from now on (`gap_for`); never under `GAP`.
    pub fn set_gap(&mut self, gap: f32) {
        self.gap = gap.max(GAP);
    }
    pub fn gap(&self) -> f32 {
        self.gap
    }
    /// The map the trail is on.
    pub fn map(&self) -> &str {
        &self.map
    }
    /// Where the Pokemon stands (map tiles, a cell's centre is its whole coordinates).
    pub fn at(&self) -> [f32; 2] {
        self.at
    }
    /// The way it is turned (a unit vector, x then z); south until it has walked.
    pub fn facing(&self) -> [f32; 2] {
        self.facing
    }
    /// How high a ledge jump has lifted it, metres.
    pub fn lift(&self) -> f32 {
        self.lift
    }
    /// It moved since the last look: its walking clip plays.
    pub fn moving(&self) -> bool {
        self.moved
    }
    /// The way it has gone since the trail began, in tiles (a hop's rhythm: one hop a tile).
    pub fn gone(&self) -> f32 {
        self.gone
    }
    /// The trail starts again at `at` on `map`: the Pokemon stands where the player does and walks out behind him.
    pub fn reset(&mut self, map: &str, at: [f32; 2]) {
        *self = Self { map: map.into(), points: vec![Point { at, weight: 1. }], at, facing: self.facing, lift: 0., gone: 0., moved: false, gap: self.gap, waits: false };
    }
    /// The trail as if the player had just walked to `head` from `from` on `map` (a still's follower, world_shots.rs `follower`): the Pokemon
    /// stands `gap` of the way back from him, on `from`'s side, and is turned the way he came from there to here.
    pub fn seed(&mut self, map: &str, from: [f32; 2], head: [f32; 2]) {
        self.reset(map, from);
        self.points.push(Point { at: head, weight: 1. });
        self.settle();
        self.moved = false;
    }
    /// Whether the Pokemon's place is water (`water(x, z)`: the cell holds water): the player surfed there, or a door or warp set him beside it.
    /// It walks behind him on land only; drawn there it stood under the sea, a flat dark shape seen through it.
    pub fn stands_in_water(&self, water: impl Fn(i32, i32) -> bool) -> bool {
        water(self.at[0].round() as i32, self.at[1].round() as i32)
    }
    /// Whether the player at `head` did not walk there from the last look: there was none, or it is farther than any step or hop.
    pub fn jumps(&self, head: [f32; 2]) -> bool {
        self.head().is_none_or(|last| gap_between(last, head) > RESET)
    }
    /// Where the player was at the last look (the head of the trail).
    pub fn head(&self) -> Option<[f32; 2]> {
        self.points.last().map(|p| p.at)
    }
    /// One look at the player: he is at `head` on `map` (`jumping`: in a ledge jump). When the map is another one, `seam` says how the player
    /// went there: `Some(by)` over a map's edge into the next map (`by` is how far the new map's coordinates are from the old one's: the
    /// trail is carried over by it and the Pokemon walks on across), `None` through a door, stairs or a script's warp (the trail starts
    /// again at the player).
    pub fn observe(&mut self, map: &str, head: [f32; 2], jumping: bool, seam: Option<[f32; 2]>) {
        let Some(last) = self.points.last().map(|p| p.at) else {
            self.reset(map, head);
            return;
        };
        if self.map != map {
            match seam {
                Some(by) => {
                    // Every point of the way moves into the new map's coordinates.
                    for p in &mut self.points {
                        p.at = [p.at[0] + by[0], p.at[1] + by[1]];
                    }
                    self.at = [self.at[0] + by[0], self.at[1] + by[1]];
                    self.map = map.into();
                }
                None => {
                    self.reset(map, head);
                    return;
                }
            }
        } else if gap_between(last, head) > RESET {
            self.reset(map, head);
            return;
        }
        // A step toward it (within 60 degrees of the line to it) leaves it standing, so he can turn to it and speak (Let's Go's
        // partner is talked to when the player turns back to it). Walked away from, or gone past, by its gap it follows again.
        let last = self.head().unwrap_or(head);
        let step = [head[0] - last[0], head[1] - last[1]];
        let to = [self.at[0] - last[0], self.at[1] - last[1]];
        let toward = step[0] * to[0] + step[1] * to[1] > 0.5 * step[0].hypot(step[1]) * to[0].hypot(to[1]);
        self.waits |= !jumping && toward && to[0].hypot(to[1]) > self.gap / 2.;
        if self.waits {
            if gap_between(head, self.at) < self.gap - 1e-3 {
                self.points.clear();
                self.points.push(Point { at: self.at, weight: 1. });
                self.points.push(Point { at: head, weight: 1. });
                self.moved = false;
                return;
            }
            self.waits = false;
        }
        let weight = if jumping { 0.5 } else { 1. };
        let n = self.points.len();
        if n >= 2 && gap_between(self.points[n - 2].at, head) < STEP && (self.points[n - 1].weight - weight).abs() < f32::EPSILON {
            self.points[n - 1].at = head;
        } else {
            self.points.push(Point { at: head, weight });
        }
        self.settle();
    }

    /// The player came through a door, stairs or a warp onto `head` on `map`, turned `facing` (a unit vector, x then z): the Pokemon is not
    /// drawn inside him but on the cell behind him, the one opposite his facing, turned the way he is.
    pub fn through_door(&mut self, map: &str, head: [f32; 2], facing: [f32; 2]) {
        self.seed(map, [head[0] - facing[0], head[1] - facing[1]], head);
    }

    /// Works out where the Pokemon is: `gap` of the way back from the head, and drops the way behind it.
    fn settle(&mut self) {
        let before = self.at;
        let mut need = self.gap;
        let mut found = None;
        for i in (1..self.points.len()).rev() {
            let (a, b) = (self.points[i - 1].at, self.points[i].at);
            let counts = gap_between(a, b) * self.points[i].weight;
            if counts >= need && counts > 0. {
                found = Some((i, 1. - need / counts));
                break;
            }
            need -= counts;
        }
        match found {
            Some((i, f)) => {
                let (a, b) = (self.points[i - 1].at, self.points[i].at);
                self.at = [a[0] + (b[0] - a[0]) * f, a[1] + (b[1] - a[1]) * f];
                let len = gap_between(a, b);
                if len > 0. {
                    self.facing = [(b[0] - a[0]) / len, (b[1] - a[1]) / len];
                }
                self.lift = if self.points[i].weight < 1. { crate::jump_rise(true, f) } else { 0. };
                self.points.drain(..i - 1);
            }
            // Not a whole step of way yet (just started, or just warped): it stands at the oldest point, under him.
            None => {
                self.at = self.points[0].at;
                self.lift = 0.;
            }
        }
        let moved_by = gap_between(before, self.at);
        self.moved = moved_by > 1e-4;
        if self.moved {
            self.gone += moved_by;
        }
    }
}

/// The cell the Pokemon is set on when the player is set down at `head` turned `facing` (warp, door, whiteout, FLY, a game just loaded):
/// the one behind him, else one beside him, else the one ahead; never his own while any of the four is free.
pub fn set_down(head: [f32; 2], facing: [f32; 2], free: impl Fn(i32, i32) -> bool) -> [f32; 2] {
    let [fx, fz] = facing;
    [[-fx, -fz], [fz, -fx], [-fz, fx], [fx, fz]]
        .into_iter()
        .map(|d| [head[0] + d[0], head[1] + d[1]])
        .find(|c| free(c[0].round() as i32, c[1].round() as i32))
        .unwrap_or(head)
}

/// Whether the player at `pos`, facing `facing` (one cell's step), speaks to the Pokemon standing at `at` with A (FP-9).
pub fn spoken_to(at: [f32; 2], pos: [f32; 2], facing: (i32, i32)) -> bool {
    let cell = |p: [f32; 2]| (p[0].round() as i32, p[1].round() as i32);
    let (him, it) = (cell(pos), cell(at));
    // The cell ahead of him, or his own where it stands in front of him (he has walked half into it).
    it == (him.0 + facing.0, him.1 + facing.1) || it == him && (at[0] - pos[0]) * facing.0 as f32 + (at[1] - pos[1]) * facing.1 as f32 > 0.
}

/// FP-2: the party Pokemon that follows (the one the player chose), by the Pokemon itself.
pub fn who(party: &[Pokemon]) -> Option<usize> {
    party.iter().position(|m| m.follows && m.species != 0)
}

/// The result of FOLLOW or WALK ALONE on a card.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Chosen {
    Follows,
    WalksAlone,
}

/// FP-1, FP-2: FOLLOW on the Pokemon in `slot`: it follows and nobody else does; on the one already following (WALK ALONE) nobody
/// follows. None when there is no Pokemon in that place.
pub fn choose(party: &mut [Pokemon], slot: usize) -> Option<Chosen> {
    let was = party.get(slot).filter(|m| m.species != 0)?.follows;
    for m in party.iter_mut() {
        m.follows = false;
    }
    party[slot].follows = !was;
    Some(if was { Chosen::WalksAlone } else { Chosen::Follows })
}

/// Why the Pokemon is not drawn beside the player now, in the order the table below asks (None when it is).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hidden {
    /// Under FireRed original nobody follows.
    RuleOff,
    NobodyChosen,
    /// FP-11: fainted, it does not follow until it is healed.
    Fainted,
    /// FP-14: its model is not installed.
    NoModel,
    /// FP-6: taller than a doorway, indoors.
    TooTallIndoors,
    /// FP-7: on a bicycle or mount whose pace its run cannot keep.
    CannotKeepUp,
    /// FP-8: the story moves the player by script.
    Scene,
    /// In a battle the field is not drawn.
    Battle,
}

/// What decides whether it is drawn: the one table every case goes through.
#[derive(Clone, Copy, Debug)]
pub struct Scene<'a> {
    pub rule: bool,
    pub mon: Option<&'a Pokemon>,
    pub model: bool,
    /// The model's height in tiles and whether the player stands inside a building.
    pub height: f32,
    pub inside: bool,
    /// Ticks a tile takes on the mount the player rides, and the model's stride speeds [Idle, Walk, Run]: None on foot.
    pub mount: Option<(u8, [f32; 3])>,
    pub scripted: bool,
    pub battle: bool,
}

/// FP-6: a Pokemon taller than a doorway does not come into a building.
pub fn too_tall_indoors(height: f32, inside: bool) -> bool {
    inside && height > DOORWAY
}

/// FP-7: whether its run keeps up with a mount that takes `ticks` ticks a tile: the run clip, at a rate it plays well at.
pub fn keeps_up(stride: [f32; 3], ticks: u8) -> bool {
    let c = gait::choose(stride, gait::step_pace(1., u16::from(ticks)));
    c.clip == 2 && !c.listed
}

pub fn hidden(s: &Scene) -> Option<Hidden> {
    if !s.rule {
        Some(Hidden::RuleOff)
    } else if s.mon.is_none() {
        Some(Hidden::NobodyChosen)
    } else if s.mon.is_some_and(|m| m.hp == 0) {
        Some(Hidden::Fainted)
    } else if !s.model {
        Some(Hidden::NoModel)
    } else if too_tall_indoors(s.height, s.inside) {
        Some(Hidden::TooTallIndoors)
    } else if s.mount.is_some_and(|(ticks, stride)| !keeps_up(stride, ticks)) {
        Some(Hidden::CannotKeepUp)
    } else if s.scripted {
        Some(Hidden::Scene)
    } else if s.battle {
        Some(Hidden::Battle)
    } else {
        None
    }
}

/// How long the Pokemon stays put away after a script last moved the player (seconds): a scene's steps with pauses between them are one scene.
pub const SCENE_HOLD: f32 = 0.6;

/// FP-8: whether a script is moving the player now, and how much of the scene's hold is left. The scene is the script's own steps after
/// it took control: the step the player's own walk finishes on the frame the script locks him (a picked-up item ball, a sign, a person)
/// is not one of them, so the Pokemon beside him stays where it is and is not blinked away (C22: the BUTTERFREE of an item pickup).
pub fn scene_hold(locked: bool, was_locked: bool, moved: bool, hold: f32, dt: f32) -> (bool, f32) {
    let hold = if locked && was_locked && moved { SCENE_HOLD } else { (hold - dt).max(0.) };
    (locked && hold > 0., hold)
}

/// Whether a battle puts the Pokemon away now. The lead stands on the field through the battle's swirl and white-out (they are drawn over the
/// field) and goes under the white; any other goes back into its ball as the battle begins. `integrated`: a world battle; `directing`: its
/// director has begun; `over_field`: the swirl and white-out are still drawn over the field.
pub fn battle_hides(active: bool, integrated: bool, directing: bool, over_field: bool, recalled: bool) -> bool {
    active && (recalled || !(integrated && (!directing || over_field)))
}

/// Seconds it takes to come out of, or go back into, its ball in the field (Let's Go: a short grow out of red light, a short shrink back).
pub const BALL_SECS: f32 = 0.35;

/// One look at how far out of its ball it is (0 in, 1 out): it grows while it should be drawn and shrinks while it should not.
pub fn out_of_ball(level: f32, drawn: bool, dt: f32) -> f32 {
    (level + if drawn { dt } else { -dt } / BALL_SECS).clamp(0., 1.)
}

/// How a battle's start treats the Pokemon beside the player: the one that leads (it fights first) walks in with no ball; any other is
/// recalled into its ball first, and the lead is thrown as usual. `out`: it stands beside the player now; `lead`: the party slot that
/// goes first; `follower`: the slot that follows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Entrance {
    /// No follower beside him: the lead comes out of its ball.
    Thrown,
    /// The follower is the lead: it walks into place, no ball.
    WalksIn,
    /// The follower is not the lead: it goes back into its ball, and the lead is thrown.
    Recalled,
}

pub fn entrance(out: bool, follower: Option<usize>, lead: usize) -> Entrance {
    match follower {
        Some(f) if out && f == lead => Entrance::WalksIn,
        Some(_) if out => Entrance::Recalled,
        _ => Entrance::Thrown,
    }
}

/// FP-9: what it does when the player talks to it (A, facing it), by how close they are: five lines in FireRed's plain style.
pub fn talk_line(name: &str, friendship: u8) -> String {
    match friendship {
        0..=49 => format!("{name} is looking away from you."),
        50..=99 => format!("{name} is watching where it steps."),
        100..=149 => format!("{name} is looking around."),
        150..=219 => format!("{name} is looking around happily."),
        _ => format!("{name} is staying close to you!"),
    }
}

/// Which of Let's Go's own mood motions it plays when talked to, by how close they are (the bands of `talk_line`): the first
/// of these its model has.
pub fn mood_clips(friendship: u8) -> &'static [&'static str] {
    match friendship {
        0..=49 => &["kw30_hate"],
        50..=99 => &["kw34_lonely"],
        100..=149 => &["kw31_question"],
        150..=219 => &["kw32_happyB", "kw32_happyA"],
        _ => &["kw32_happyA"],
    }
}

/// How long the ball takes the Pokemon in, and how long it takes to open and let it out: the battle's own (battle_director.rs ABSORB_SECS and
/// OPEN_SECS, which a test below holds equal), so the follower goes into and comes out of its ball with the same look as the battle's send-out.
pub const BALL_IN_SECS: f32 = 20. / 60.;
pub const BALL_OUT_SECS: f32 = 21. / 60.;

/// The follower going into its ball and coming out of it: when a battle starts it goes in (the start's rings play over the field), when the
/// battle is over it comes out as the field returns, and when the lead is changed in the team the new one comes out after the old one is in.
/// `step` answers a size from 0 (inside the ball) to 1 (out), the same shrink the battle gives a recalled Pokemon (`inside`), and the ball's
/// clip at its moment (the battle's Absorb and Open clips, played over the same lengths) while one plays.
#[derive(Clone, Debug, Default)]
pub struct Pop {
    /// The key of what was drawn at the last look (None: nobody was).
    last: Option<String>,
    battle: bool,
    /// Seconds into the one that plays now (negative: waiting for the old lead to go in first), and which one (true: coming out).
    play: Option<(bool, f32)>,
    /// The battle that is on began with this follower walking in (no ball); its end is no ball either.
    walked: bool,
}

/// What `Pop::step` says of one look.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Look {
    /// The Pokemon's size from 0 (inside its ball) to 1.
    pub size: f32,
    /// The ball while one plays: whether the Pokemon is coming out (the Open clip) or going in (the Absorb clip), and seconds into that clip.
    pub ball: Option<(bool, f32)>,
}

impl Pop {
    /// One look: `want` is the key of what the follower rules say stands beside the player now (None: nothing; a battle does not count against it)
    /// and `battle` whether a battle is on. None when nothing is drawn at all.
    /// `walks_in`: the battle's start has this Pokemon (the lead) walk into the battle itself, so it goes into no ball: it stays drawn, whole,
    /// while the start's swirl shows the field (the caller says so with `walks_in`), and it is simply there again when the battle is over.
    pub fn step(&mut self, want: Option<&str>, battle: bool, walks_in: bool, dt: f32) -> Option<Look> {
        if battle && !self.battle && self.last.is_some() {
            self.walked = walks_in;
            if !walks_in {
                self.play = Some((false, 0.));
            }
        } else if !battle && self.battle && want.is_some() && !self.walked {
            self.play = Some((true, 0.));
        } else if !battle && self.last.is_some() && want.is_some() && self.last.as_deref() != want {
            // The lead was changed: the old one goes in, then the new one comes out.
            self.play = Some((true, -BALL_IN_SECS));
        }
        if !battle {
            self.walked = false;
        }
        self.battle = battle;
        self.last = want.map(str::to_string);
        let look = match self.play.as_mut() {
            Some((out, t)) => {
                *t += dt;
                let (len, out, t) = (if *out { BALL_OUT_SECS } else { BALL_IN_SECS }, *out, *t);
                let k = (t / len).clamp(0., 1.);
                let size = if out { k } else { 1. - k };
                let size = size * size * (3. - 2. * size);
                if t >= len {
                    self.play = None;
                }
                Some(Look { size: size.max(0.001), ball: (t >= 0.).then_some((out, t.min(len))) })
            }
            None => (!battle && want.is_some()).then_some(Look { size: 1., ball: None }),
        };
        if battle && self.play.is_none() {
            return (walks_in && self.walked && want.is_some()).then_some(Look { size: 1., ball: None });
        }
        look
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_followers_mood_goes_by_how_close_they_are() {
        let asked = |f| super::mood_clips(f);
        assert_eq!(asked(0), ["kw30_hate"]);
        assert_eq!(asked(49), ["kw30_hate"]);
        assert_eq!(asked(50), ["kw34_lonely"]);
        assert_eq!(asked(100), ["kw31_question"]);
        assert_eq!(asked(150), ["kw32_happyB", "kw32_happyA"], "the second happy one where the pack has it");
        assert_eq!(asked(220), ["kw32_happyA"]);
        assert_eq!(asked(255), ["kw32_happyA"]);
    }

    #[test]
    fn set_down_anywhere_it_stands_on_a_free_cell_behind_him_never_on_his_own() {
        let open = |_: i32, _: i32| true;
        assert_eq!(set_down([4., 7.], [0., -1.], open), [4., 8.], "behind him");
        for facing in [[0., 1.], [1., 0.], [-1., 0.], [0., -1.]] {
            assert_ne!(set_down([4., 7.], facing, open), [4., 7.]);
        }
        let wall_behind = set_down([4., 7.], [0., -1.], |_, z| z != 8);
        assert!(wall_behind[1] == 7. && wall_behind[0] != 4., "beside him: {wall_behind:?}");
        assert_eq!(set_down([4., 7.], [0., -1.], |x, z| (x, z) == (4, 6)), [4., 6.], "ahead, the only one free");
        let mut t = Trail::default();
        assert!(t.jumps([4., 7.]), "no look yet");
        t.reset("m", [4., 7.]);
        assert!(!t.jumps([4., 8.]) && t.jumps([14., 7.]), "a step is walked, a FLY on the same map is not");
    }

    #[test]
    fn a_pokemon_whose_place_is_water_is_known_to_stand_in_it() {
        // Through a warp onto (3, 3) facing north, with the sea on the row behind him.
        let mut t = super::Trail::default();
        t.through_door("m", [3., 3.], [0., -1.]);
        assert!(t.stands_in_water(|_, z| z == 4), "the cell behind him is the sea: {:?}", t.at());
        assert!(!t.stands_in_water(|_, z| z == 2), "water before him is not under the Pokemon");
    }
    use super::*;

    fn a_mon() -> Pokemon {
        Pokemon {
            species: 7, personality: 1, ot_id: 1, experience: 0, level: 5, ivs: [0; 6], evs: [0; 6], stats: [20; 6], hp: 20, moves: [33, 0, 0, 0], pp: [35, 0, 0, 0],
            ot_female: false, pp_bonuses: 0, friendship: 70, ability_num: 0, held_item: 0, status: 0, poke_ball: 4, nickname: None, ot_name: None, mail: None, owed_moves: Vec::new(),
            forgotten: Vec::new(), form: 0, met_place: None, follows: false, size: crate::size::average(), pokerus: 0, conditions: [0; 5], is_egg: false,
        }
    }

    #[test]
    fn an_item_pickup_never_blinks_the_follower_away_but_a_scene_still_does() {
        // The pickup: the script locks the player on the frame his own step lands (he "moved" that frame), then he stands.
        let (mut hold, mut was) = (0., false);
        let mut hidden = false;
        for (locked, moved) in [(false, true), (true, true), (true, false), (true, false), (true, false), (false, false)] {
            let (scripted, h) = scene_hold(locked, was, moved, hold, 0.016);
            hold = h;
            was = locked;
            hidden |= scripted;
        }
        assert!(!hidden, "no frame of an item pickup hides it");
        // A scene: the script walks him after it took control.
        let (mut hold, mut was, mut hid) = (0., false, false);
        for (locked, moved) in [(true, false), (true, true), (true, true)] {
            let (scripted, h) = scene_hold(locked, was, moved, hold, 0.016);
            (hold, was) = (h, locked);
            hid |= scripted;
        }
        assert!(hid, "a script that moves him still puts it away");
    }

    #[test]
    fn the_follower_is_never_hidden_through_a_battle_s_start_until_the_white() {
        // The lead: no battle, the battle begun but not directed, the swirl over the field: drawn every frame; under the white: put away.
        for (active, directing, over_field) in [(false, false, false), (true, false, false), (true, true, true), (true, true, true)] {
            assert!(!battle_hides(active, true, directing, over_field, false), "{active} {directing} {over_field}");
        }
        assert!(battle_hides(true, true, true, false, false), "under the white it goes");
        // Another follower is recalled the moment the battle begins; a panel battle (no world) hides as always.
        assert!(battle_hides(true, true, false, false, true));
        assert!(battle_hides(true, false, false, false, false));
    }

    #[test]
    fn the_lead_walks_in_and_another_is_recalled() {
        assert_eq!(entrance(true, Some(0), 0), Entrance::WalksIn);
        assert_eq!(entrance(true, Some(2), 0), Entrance::Recalled);
        assert_eq!(entrance(false, Some(0), 0), Entrance::Thrown, "put away already: thrown as usual");
        assert_eq!(entrance(true, None, 0), Entrance::Thrown);
        assert_eq!(out_of_ball(0., true, BALL_SECS), 1.);
        assert_eq!(out_of_ball(1., false, BALL_SECS / 2.), 0.5);
    }

    fn walk(trail: &mut Trail, from: [f32; 2], to: [f32; 2], jump: bool) {
        // 16 frames a tile, as the game draws a step.
        let n = (gap_between(from, to).ceil() as usize).max(1) * 16;
        for i in 1..=n {
            let f = i as f32 / n as f32;
            trail.observe("a", [from[0] + (to[0] - from[0]) * f, from[1] + (to[1] - from[1]) * f], jump, None);
        }
    }

    #[test]
    fn it_stands_on_the_tile_he_left_after_each_step_and_turns_corners_on_his_path() {
        let mut t = Trail::default();
        t.reset("a", [5., 5.]);
        assert_eq!(t.at(), [5., 5.], "under him until he has walked a tile");
        walk(&mut t, [5., 5.], [5., 4.], false);
        assert!((gap_between(t.at(), [5., 5.])) < 1e-3, "{:?}", t.at());
        walk(&mut t, [5., 4.], [5., 3.], false);
        assert!((gap_between(t.at(), [5., 4.])) < 1e-3);
        walk(&mut t, [5., 3.], [6., 3.], false);
        assert!((gap_between(t.at(), [5., 3.])) < 1e-3, "the corner cell, not a cut across it: {:?}", t.at());
        assert!(t.moving());
        assert_eq!(t.facing(), [1., 0.], "turned the way it walks");
    }

    #[test]
    fn a_ledge_jump_is_one_tile_of_the_way_and_the_follower_jumps_after_him() {
        let mut t = Trail::default();
        t.reset("a", [5., 5.]);
        walk(&mut t, [5., 5.], [5., 6.], false);
        walk(&mut t, [5., 6.], [5., 8.], true);
        assert!(gap_between(t.at(), [5., 6.]) < 1e-3, "on the cell he took off from, not in the air: {:?}", t.at());
        walk(&mut t, [5., 8.], [5., 9.], false);
        assert!(gap_between(t.at(), [5., 8.]) < 1e-3, "landed where he did: {:?}", t.at());
    }

    #[test]
    fn a_look_with_no_seam_starts_it_at_the_player_and_a_map_edge_carries_it_across() {
        let mut t = Trail::default();
        t.reset("a", [5., 5.]);
        walk(&mut t, [5., 5.], [5., 4.], false);
        t.observe("b", [2., 2.], false, None);
        assert_eq!((t.map(), t.at()), ("b", [2., 2.]), "a look with no seam (a scene's, a still's): it starts where he is; a door of the field goes through through_door");
        let mut t = Trail::default();
        t.reset("a", [5., 1.]);
        walk(&mut t, [5., 1.], [5., 0.], false);
        // North over the edge into the map above: the cell beyond the edge, (5, -1), is that map's (7, 19).
        t.observe("b", [7., 19.], false, Some([2., 20.]));
        assert_eq!(t.map(), "b");
        assert!(gap_between(t.at(), [7., 20.]) < 1e-3, "the cell he left, in the new map's coordinates: {:?}", t.at());
    }

    #[test]
    fn after_a_door_it_stands_on_the_cell_behind_him_not_inside_him() {
        for (facing, behind) in [([0., 1.], [2., 1.]), ([0., -1.], [2., 3.]), ([1., 0.], [1., 2.]), ([-1., 0.], [3., 2.])] {
            let mut t = Trail::default();
            t.reset("a", [5., 5.]);
            walk(&mut t, [5., 5.], [5., 4.], false);
            t.through_door("b", [2., 2.], facing);
            assert_eq!(t.map(), "b");
            assert!(gap_between(t.at(), behind) < 1e-3, "facing {facing:?}: on the cell behind him {behind:?}, not on his own: {:?}", t.at());
            assert_eq!(t.facing(), facing, "turned the way he is");
            assert!(!t.moving(), "it has not walked: it stands there");
        }
    }

    #[test]
    fn after_a_door_his_first_step_has_it_walk_on_from_behind_him() {
        let mut t = Trail::default();
        t.through_door("b", [2., 2.], [0., 1.]);
        walk_in(&mut t, "b", [2., 2.], [2., 3.]);
        assert!(gap_between(t.at(), [2., 2.]) < 1e-3, "on the cell he left, one behind him: {:?}", t.at());
        assert_eq!(t.facing(), [0., 1.]);
    }

    fn walk_in(trail: &mut Trail, map: &str, from: [f32; 2], to: [f32; 2]) {
        let n = (gap_between(from, to).ceil() as usize).max(1) * 16;
        for i in 1..=n {
            let f = i as f32 / n as f32;
            trail.observe(map, [from[0] + (to[0] - from[0]) * f, from[1] + (to[1] - from[1]) * f], false, None);
        }
    }

    #[test]
    fn choosing_is_by_the_pokemon_and_walking_alone_clears_it() {
        let mon = |species| Pokemon { species, ..a_mon() };
        let mut party = vec![mon(7), mon(25), mon(1)];
        assert_eq!(who(&party), None, "nobody follows until the player chooses");
        assert_eq!(choose(&mut party, 1), Some(Chosen::Follows));
        party.swap(0, 1);
        assert_eq!(who(&party), Some(0), "reordering the team changes nothing: it is the Pokemon");
        assert_eq!(choose(&mut party, 2), Some(Chosen::Follows));
        assert_eq!(party.iter().filter(|m| m.follows).count(), 1, "one at a time");
        assert_eq!(choose(&mut party, 2), Some(Chosen::WalksAlone));
        assert_eq!(who(&party), None);
    }

    #[test]
    fn the_table_puts_it_away_for_each_reason_and_for_none_else() {
        let mut mon = a_mon();
        mon.hp = 20;
        let base = Scene { rule: true, mon: Some(&mon), model: true, height: 0.5, inside: false, mount: None, scripted: false, battle: false };
        assert_eq!(hidden(&base), None);
        assert_eq!(hidden(&Scene { rule: false, ..base }), Some(Hidden::RuleOff));
        assert_eq!(hidden(&Scene { mon: None, ..base }), Some(Hidden::NobodyChosen));
        assert_eq!(hidden(&Scene { model: false, ..base }), Some(Hidden::NoModel));
        assert_eq!(hidden(&Scene { height: 2.2, inside: true, ..base }), Some(Hidden::TooTallIndoors));
        assert_eq!(hidden(&Scene { height: 2.2, inside: false, ..base }), None, "out again outside");
        assert_eq!(hidden(&Scene { scripted: true, ..base }), Some(Hidden::Scene));
        // A mount: a run made for 3 tiles a second keeps up with 8 ticks a tile (7.5 a second) and not with the bicycle's 6 (10 a second).
        assert_eq!(hidden(&Scene { mount: Some((8, [1., 1., 3.])), ..base }), None);
        assert_eq!(hidden(&Scene { mount: Some((6, [1., 1., 3.])), ..base }), Some(Hidden::CannotKeepUp));
        assert_eq!(hidden(&Scene { mount: Some((8, [0.; 3])), ..base }), Some(Hidden::CannotKeepUp), "no run clip: it waits in its ball");
        let fainted = Pokemon { hp: 0, ..mon.clone() };
        assert_eq!(hidden(&Scene { mon: Some(&fainted), ..base }), Some(Hidden::Fainted));
    }

    /// Smooth following: a corner is a quick swing the short way round, never a flip, and a long step of time ends at the new heading.
    #[test]
    fn it_swings_round_a_corner_the_short_way_and_arrives() {
        let (east, south, west) = ([1., 0.], [0., 1.], [-1., 0.]);
        let a = ease_facing(east, south, 1. / 60.);
        assert!(a[0] > 0.9 && a[1] > 0. && a[1] < 0.5, "a frame turns a part of the way: {a:?}");
        let mut f = east;
        for _ in 0..30 {
            f = ease_facing(f, south, 1. / 60.);
        }
        assert!((f[0]).abs() < 1e-3 && (f[1] - 1.).abs() < 1e-3, "half a second is a quarter turn done: {f:?}");
        let b = ease_facing(south, west, 1. / 60.);
        assert!(b[0] < 0. && b[1] > 0.9, "south to west goes through south-west, not the long way: {b:?}");
        assert_eq!(ease_facing(east, east, 1.), east, "no turn wanted, none made");
    }

    /// The frames the game draws by: RED walks east, steps with a half-beat gap between steps, then turns south at a corner. The clip never
    /// flips to standing in a gap, the heading turns over several frames and not in one, and a warp shows the new heading at once.
    #[test]
    fn the_drawn_follower_holds_its_clip_between_steps_and_swings_at_a_corner() {
        let dt = 1. / 60.;
        let (mut shown, mut still) = (None, 0.);
        let mut standing_in_a_gap = 0;
        let mut headings = Vec::new();
        for frame in 0..180 {
            // A step is 18 frames moving, then 6 frames of gap; the corner comes at frame 90.
            let moving = frame % 24 < 18;
            let face = if frame < 90 { [1., 0.] } else { [0., 1.] };
            let (f, s, on) = smooth(shown, still, face, moving, 1., dt);
            (shown, still) = (Some(f), s);
            if frame > 0 && frame % 24 >= 18 && !on {
                standing_in_a_gap += 1;
            }
            headings.push(f);
        }
        assert_eq!(standing_in_a_gap, 0, "a gap of {} frames is shorter than the hold", 6);
        let turning = headings[90..].iter().take_while(|h| h[0] > 0.01).count();
        assert!(turning >= 4 && turning < 30, "the corner takes a few frames, not one and not a second: {turning}");
        // Stopped for good: the clip ends after the hold.
        let (_, still_end, on) = smooth(shown, 0.5, [0., 1.], false, 1., dt);
        assert!(!on && still_end > STOP_HOLD, "standing once the trail has been still past the hold");
        // A warp (gone 0): the heading is the new one at once, whatever it was.
        let (warped, _, _) = smooth(Some([1., 0.]), 0., [-1., 0.], false, 0., dt);
        assert_eq!(warped, [-1., 0.]);
    }

    /// The follower goes into its ball when a battle starts, comes out when it is over, and a changed lead comes out after the old one is in;
    /// the lengths are the battle's own.
    #[test]
    fn the_follower_goes_into_its_ball_and_comes_out_like_the_battles_send_out() {
        assert_eq!((BALL_IN_SECS, BALL_OUT_SECS), (20. / 60., 21. / 60.), "the battle send-out's own lengths (battle_director ABSORB_SECS, OPEN_SECS)");
        let dt = 1. / 60.;
        let mut pop = Pop::default();
        assert_eq!(pop.step(Some("025"), false, false, dt), Some(Look { size: 1., ball: None }), "standing beside the player: full size, no ball");
        // A battle starts: it shrinks into the ball and is gone when the ball has it.
        let mut sizes = vec![];
        for _ in 0..40 {
            sizes.push(pop.step(Some("025"), true, false, dt).map(|l| l.size));
        }
        assert!(sizes[0].unwrap() < 1. && sizes[5].unwrap() < sizes[0].unwrap(), "it shrinks: {sizes:?}");
        assert_eq!(sizes.last().copied().flatten(), None, "and then it is not drawn in the battle");
        // The battle is over: it comes out, growing to its full size and staying there.
        let looks: Vec<Look> = (0..40).map(|_| pop.step(Some("025"), false, false, dt).unwrap()).collect();
        assert!(looks[0].ball.is_some_and(|(out, _)| out) && looks[39].ball.is_none(), "the ball opens while it comes out and is gone when it is out");
        let out: Vec<f32> = looks.iter().map(|l| l.size).collect();
        assert!(out[0] < 0.1 && out.windows(2).all(|w| w[1] >= w[0]) && out[39] == 1., "it grows out: {out:?}");
        // Another lead: nothing for the length of the old one going in, then the new one comes out.
        let first = pop.step(Some("004"), false, false, dt).unwrap().size;
        assert!(first < 0.01, "the old one is in the ball first");
        let rest: Vec<f32> = (0..60).map(|_| pop.step(Some("004"), false, false, dt).unwrap().size).collect();
        assert!(rest[0] < 0.01 && rest[59] == 1., "then the new one comes out");
        // Nobody follows: nothing is drawn, no ball.
        assert_eq!(pop.step(None, false, false, dt), None);
        // The first look at a follower (a map loaded, a warp) is no ball.
        let mut fresh = Pop::default();
        assert_eq!(fresh.step(Some("025"), false, false, dt).map(|l| l.size), Some(1.));
    }

    #[test]
    fn the_biggest_followers_rest_clear_of_his_capsule() {
        // Footprints in metres (width, height, depth) of the largest followers; the walk is a long straight line.
        let kinds: [(&str, [f32; 3]); 5] = [
            ("GYARADOS", [2.4, 6.5, 4.0]), ("ONIX", [1.5, 8.8, 3.0]), ("SNORLAX", [2.6, 2.1, 2.4]),
            ("LAPRAS", [2.2, 2.5, 3.4]), ("DRAGONITE", [2.2, 2.2, 1.8]),
        ];
        for (name, size) in kinds {
            let mut t = Trail::default();
            t.reset("a", [5., 30.]);
            t.set_gap(gap_for(size, None));
            let mut head = [5., 30.];
            for _ in 0..20 {
                walk(&mut t, head, [head[0], head[1] - 1.], false);
                head[1] -= 1.;
            }
            let radius = size[0].max(size[2]) / 2.;
            let d = gap_between(t.at(), head);
            assert!(d >= crate::free::RADIUS + radius - 1e-3, "{name} rests {d} from him, inside his capsule");
        }
    }
}

/// Whether the player at `pos`, turned `facing`, looks down the lane at the Pokemon at `at` that walks `gap` behind him: a big one stands
/// more than a cell off, and in a one-wide lane turning to it is all he can do (BUG-5e1a7c9b).
pub fn down_the_lane(at: [f32; 2], pos: [f32; 2], facing: (i32, i32), gap: f32) -> bool {
    let (dx, dz) = (at[0].round() - pos[0].round(), at[1].round() - pos[1].round());
    let (along, aside) = (dx * facing.0 as f32 + dz * facing.1 as f32, dx * facing.1 as f32 - dz * facing.0 as f32);
    aside == 0. && along > 0. && along <= gap + 0.5
}


#[cfg(test)]
#[path = "follower_talk_tests.rs"]
mod talk_tests;

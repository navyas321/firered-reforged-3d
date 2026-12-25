//! How a model's Walk and Run clips are chosen and played while it moves in the field (BL-3183).
//!
//! One clip for one kind of movement: it is chosen when the movement starts, from the model's own stride speeds (the
//! speed at which the ground must pass under the model for a planted foot to stay where it is, measured by the
//! importer from the made clips, tools/letsgo/stride_speed.py) and the movement's own pace (FireRed's step: 16 ticks
//! a tile for a walk, 8 for a run, 32 for a slow one; a roaming Pokemon's own roam speed), and kept until the
//! movement ends. The playback rate is the pace over the stride speed, so a planted foot stands. Nothing here reads a
//! speed measured from the drawn position, so nothing swaps in the middle of a step.

/// FireRed's ticks a second (the GBA's 59.7275 Hz): a step of N ticks over one tile has the pace TICKS_HZ / N.
pub const TICKS_HZ: f32 = crate::TICK_HZ as f32;
/// The playback rates a clip is played at without a word; the rate the other clip would need decides first.
pub const RATE_LO: f32 = 0.6;
pub const RATE_HI: f32 = 2.5;
/// When neither clip is inside RATE_LO..=RATE_HI the nearer is used at its true rate, up to this and down to RATE_FLOOR
/// (the tool's report lists those models: tools/letsgo/stride_report.py).
pub const RATE_EDGE: f32 = 3.0;
pub const RATE_FLOOR: f32 = 0.25;
/// A movement that has stopped being seen for this long (seconds) has ended: a frame between two simulation ticks, or
/// the one tick between two tile steps, is not a stop.
pub const GRACE_S: f32 = 0.06;

/// The pace (tiles a second) of a step of `ticks` ticks over `tiles` tiles.
pub fn step_pace(tiles: f32, ticks: u16) -> f32 {
    if ticks == 0 {
        0.
    } else {
        tiles * TICKS_HZ / f32::from(ticks)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Choice {
    /// 1 Walk or 2 Run (the clips' places in the model's motions).
    pub clip: usize,
    pub rate: f32,
    /// Neither clip was inside the usual rates (RATE_LO..=RATE_HI): the nearer plays at its true rate.
    pub listed: bool,
}

/// The clip a movement at `pace` plays, from `stride` ([Idle, Walk, Run] stride speeds, 0 = none): of the clips whose
/// rate is inside RATE_LO..=RATE_HI the one nearest rate 1; none inside: the nearest at its true rate, kept between
/// RATE_FLOOR and RATE_EDGE. A model that has no stride speed at all plays Walk at rate 1 (as it always did).
pub fn choose(stride: [f32; 3], pace: f32) -> Choice {
    choose_edged(stride, [0.; 3], pace)
}

/// `choose` with each clip's own edge (`edge`: [Idle, Walk, Run], the importer's `clip_rate`): a clip whose true rate is above RATE_EDGE is played at
/// it up to its edge when that is above RATE_EDGE, else up to RATE_EDGE. The edge is written only for a clip that stands its planted foot there.
pub fn choose_edged(stride: [f32; 3], edge: [f32; 3], pace: f32) -> Choice {
    let pace = if pace.is_finite() && pace > 0. { pace } else { TICKS_HZ / 16. };
    let cands: Vec<(usize, f32)> = [1usize, 2].into_iter().filter(|c| stride[*c] > 0.).map(|c| (c, pace / stride[c])).collect();
    let nearest = |it: &[(usize, f32)]| it.iter().copied().min_by(|a, b| a.1.ln().abs().total_cmp(&b.1.ln().abs()));
    let inside: Vec<(usize, f32)> = cands.iter().copied().filter(|(_, r)| (RATE_LO..=RATE_HI).contains(r)).collect();
    if let Some((clip, rate)) = nearest(&inside) {
        return Choice { clip, rate, listed: false };
    }
    match nearest(&cands) {
        Some((clip, rate)) => {
            let hi = Some(edge[clip]).filter(|e| e.is_finite() && *e > RATE_EDGE).unwrap_or(RATE_EDGE);
            Choice { clip, rate: rate.clamp(RATE_FLOOR, hi), listed: true }
        }
        None => Choice { clip: 1, rate: 1., listed: false },
    }
}

/// Whether a model whose importer wrote `hop_over` (the lowest FireRed pace its feet cannot keep, 0 = none) hops on its standing clip at `pace`
/// instead of playing a Walk or Run clip: at that pace and above (a hundredth of a tile a second of slack for the pace the importer wrote).
pub fn hops(hop_over: f32, pace: Option<f32>) -> bool {
    hop_over.is_finite() && hop_over > 0. && pace.is_some_and(|p| p.is_finite() && p + 0.01 >= hop_over)
}

/// While a movement goes on the clip it plays is kept as long as its rate is inside RATE_LO / KEEP_BAND ..= RATE_HI *
/// KEEP_BAND and not much further from 1 than the other clip's would be (a stick tilted a little more or less, or
/// wobbling at the edge of the range, does not swap the clip; the player's walk becoming his run does, because the other
/// clip is then the one that suits).
pub fn keep_or_choose(stride: [f32; 3], pace: f32, playing: Option<usize>) -> Choice {
    keep_or_choose_edged(stride, [0.; 3], pace, playing)
}
/// `keep_or_choose` with each clip's own edge (`choose_edged`).
pub fn keep_or_choose_edged(stride: [f32; 3], edge: [f32; 3], pace: f32, playing: Option<usize>) -> Choice {
    let best = choose_edged(stride, edge, pace);
    if let Some(clip) = playing.filter(|c| (1..=2).contains(c) && stride[*c] > 0.) {
        let rate = pace / stride[clip];
        if rate.is_finite() && (RATE_LO / KEEP_BAND..=RATE_HI * KEEP_BAND).contains(&rate) && (best.listed || rate.ln().abs() <= best.rate.ln().abs() + KEEP_MARGIN) {
            return Choice { clip, rate, listed: false };
        }
    }
    best
}
/// How much further from rate 1 (as a natural logarithm: 0.6 is a factor of 1.8) the clip being played may be than the
/// other before the other is taken, and how far outside the usual rates it is kept (a factor).
const KEEP_MARGIN: f32 = 0.6;
const KEEP_BAND: f32 = 1.3;

/// A clip's own time against the walk's phase (tools/letsgo/stride_speed.py, `choose_warp`): a planted foot of a clip does not travel
/// back at one speed through its stance, so no single playback rate keeps it still. The clip is played through this curve instead: the
/// phase of the walk goes round at the playback rate over the clip's length, as it always did, and the clip is shown at the moment the
/// curve gives for that phase, which is slower where the foot is planted and quicker in the swing. Only the timing inside a cycle
/// changes; the cycle takes as long as before.
#[derive(Clone, Debug, PartialEq)]
pub struct Warp {
    /// The clip's length in seconds.
    pub dur: f32,
    /// (phase, clip fraction) pairs, both rising from (0, 0) to (1, 1).
    knots: Vec<(f32, f32)>,
}

impl Warp {
    /// None unless the knots make a curve: at least 3, from (0, 0) to (1, 1), neither coordinate ever falling, and a clip with a length.
    pub fn new(dur: f32, knots: Vec<(f32, f32)>) -> Option<Self> {
        let ok = dur.is_finite() && dur > 0.05 && knots.len() >= 3 && knots[0] == (0., 0.) && knots[knots.len() - 1] == (1., 1.)
            && knots.windows(2).all(|w| w[0].0.is_finite() && w[1].0.is_finite() && w[1].0 >= w[0].0 && w[1].1 >= w[0].1 && w[1].1.is_finite());
        ok.then_some(Self { dur, knots })
    }
    fn at(&self, x: f32, from: fn(&(f32, f32)) -> f32, to: fn(&(f32, f32)) -> f32) -> f32 {
        let i = self.knots.partition_point(|k| from(k) <= x).clamp(1, self.knots.len() - 1);
        let (a, b) = (self.knots[i - 1], self.knots[i]);
        let span = from(&b) - from(&a);
        if span <= 1e-9 { to(&b) } else { to(&a) + (to(&b) - to(&a)) * ((x - from(&a)) / span).clamp(0., 1.) }
    }
    /// The moment of the clip (a fraction of its length, 0 to 1) shown at `phase` (any number: the walk goes round).
    pub fn clip_fraction(&self, phase: f32) -> f32 {
        self.at(phase.rem_euclid(1.), |k| k.0, |k| k.1)
    }
    /// The phase at which a moment of the clip (a fraction of its length) is shown: where a walk that starts at a foot's landing starts.
    pub fn phase_of(&self, fraction: f32) -> f32 {
        self.at(fraction.clamp(0., 1.), |k| k.1, |k| k.0)
    }
    /// The phase `dt` seconds on, with the clip playing at `rate`.
    pub fn advance(&self, phase: f32, rate: f32, dt: f32) -> f32 {
        (phase + rate * dt / self.dur).rem_euclid(1.)
    }
}

/// No walking clip goes round more often than this a second, and no hop comes more often (BUG-5e1a7b55: a short-legged follower's legs went
/// round 6 to 9 times a second beside RED; Let's Go's own go round 2 to 3 times).
pub const CYCLES_MAX: f32 = 3.0;
/// The least share of a clip with every limb off the ground for its flight to be lengthened.
pub const AIR_MIN: f32 = 0.10;
/// The part of a clip in the air is never played slower than this against the clip's own speed.
pub const AIR_RATE_MIN: f32 = RATE_LO;
/// The part with a foot down is never played faster than this (the importer's RATE_TRUE_MAX).
pub const GROUND_RATE_MAX: f32 = 10.0;
const GRAVITY: f32 = 9.81;
/// The height of a hop (the follower's, and the wandering ones'), and the time a hop cut short takes to come down from it.
pub const HOP_M: f32 = crate::follower::HOP;
const HOP_FALL_S: f32 = 0.10;
/// The time a bound's extra rise takes to go when the movement ends: the clip's own blend to standing.
const RISE_FALL_S: f32 = 0.15;
/// The bound's rise never changes faster than this, metres a second: more than any bound of its own moves (GRAVITY / (2 CYCLES_MAX),
/// 1.6 at 3), so it only takes the jump out of a change of pace.
const LIFT_MOST_S: f32 = 2.3;
/// At a walk no bound rises more than this above the clip's own height: the leap of the walk the owner saw and called right (D-1800,
/// "Now is perfect"; the film tree's figure). Gravity asks a little more of PIKACHU and more of a few others.
const RISE_MOST: f32 = 0.062;
/// The most any bound rises: what gravity asks of a flight as long as a whole cycle.
const RISE_EVER: f32 = GRAVITY / 8. / (CYCLES_MAX * CYCLES_MAX);
/// The bound's rise at a pace: the film's at a walk, and at every pace for a kind seen right in that film (`Legs::held`). Another kind
/// going faster rises as its flight's own time takes: held at the walk's figure its run hung in the air (PICHU: 0.32 s in the air for a
/// 6.6 cm arc).
fn rise_most(pace: f32, held: bool) -> f32 {
    if held || pace <= TICKS_HZ / 16. * 1.5 { RISE_MOST } else { RISE_EVER }
}

/// What one model's walking clips are, for the plan: [Idle, Walk, Run] of each.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Legs {
    /// The speed the ground must pass under the model at rate 1 (measured, else Let's Go's recorded travel; 0 = none).
    pub stride: [f32; 3],
    /// The importer's `clip_rate` (`choose_edged`).
    pub edge: [f32; 3],
    /// The importer's `hop_over` (`hops`).
    pub hop_over: f32,
    /// Each clip's length in seconds (`clip_s`; 0 = an import from before it).
    pub dur: [f32; 3],
    /// Whether the stride is a measured planted foot.
    pub measured: [bool; 3],
    /// The phase at which each clip is started: a foot has just been planted.
    pub start: [f32; 3],
    /// The stretches of each clip with every limb off the ground (`clip_air`), in the walk's phase (start, end; end past 1 goes round).
    /// None: an import from before it.
    pub air: Option<[Vec<(f32, f32)>; 3]>,
    /// The owner has seen this kind go and called it right: its leap stays the film's at every pace (PIKACHU).
    pub held: bool,
}

/// How a model goes at a pace.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Plan {
    /// The clip at one rate, as it always was.
    Clip { clip: usize, rate: f32 },
    /// The clip goes round every `period` seconds: the part with a foot down at `ground_rate` (the foot stands), the part in the air at `air_rate`.
    Bound { clip: usize, ground_rate: f32, air_rate: f32, period: f32 },
    /// The standing clip, lifted, one hop every `tiles` tiles.
    Hop { tiles: u32 },
}

/// How many tiles one hop covers at `pace`, so that hops come no more than CYCLES_MAX times a second.
pub fn hop_tiles(pace: f32) -> u32 {
    hop_tiles_at(CYCLES_MAX, pace)
}
fn hop_tiles_at(cap: f32, pace: f32) -> u32 {
    ((pace - 0.001) / cap).ceil().max(1.) as u32
}

/// The plan for a movement at `pace`; `playing`: the clip being played now (`keep_or_choose`).
pub fn plan(legs: &Legs, pace: f32, playing: Option<usize>) -> Plan {
    plan_at(CYCLES_MAX, legs, pace, playing)
}
/// `plan` under a cap of `cap` cycles a second (the tests hold their numbers at one cap, whatever CYCLES_MAX is).
fn plan_at(cap: f32, legs: &Legs, pace: f32, playing: Option<usize>) -> Plan {
    let pace = if pace.is_finite() && pace > 0. { pace } else { TICKS_HZ / 16. };
    let chosen = keep_or_choose_edged(legs.stride, legs.edge, pace, playing);
    let clip = chosen.clip;
    let (stride, dur) = (legs.stride[clip], legs.dur[clip]);
    let today = if hops(legs.hop_over, Some(pace)) { Plan::Hop { tiles: hop_tiles_at(cap, pace) } } else { Plan::Clip { clip, rate: chosen.rate } };
    // the rate at which a planted foot stands, and the cycles a second it makes
    let ground_rate = if stride > 0. { pace / stride } else { 0. };
    if dur <= 0. || ground_rate / dur <= cap + 1e-3 {
        return today;
    }
    if !legs.measured[clip] {
        // no planted foot, nothing to slide: the clip is only held back
        return match today {
            Plan::Clip { .. } => Plan::Clip { clip, rate: chosen.rate.min(cap * dur) },
            other => other,
        };
    }
    let Some(air) = &legs.air else { return today };
    let share: f32 = air[clip].iter().map(|(a, b)| b - a).sum();
    let period = 1. / cap;
    let flight = period - (1. - share) * dur / ground_rate;
    let air_rate = if flight > 0. { share * dur / flight } else { 0. };
    if share >= AIR_MIN && ground_rate <= GROUND_RATE_MAX + 1e-3 && air_rate >= AIR_RATE_MIN {
        Plan::Bound { clip, ground_rate, air_rate, period }
    } else {
        Plan::Hop { tiles: hop_tiles_at(cap, pace) }
    }
}

/// A bound's clock: the phase of the walk goes round slower in the air than on the ground, and the body rises by the height gravity asks
/// for the longer flight.
#[derive(Clone, Debug, PartialEq)]
pub struct Bound {
    /// (start, length) of each stretch in the air, in phase.
    air: Vec<(f32, f32)>,
    /// Phase a second, with a foot down and in the air.
    ground: f32,
    flight: f32,
    /// Each stretch's extra rise at its middle, metres.
    peak: Vec<f32>,
}

impl Bound {
    pub fn new(stretches: &[(f32, f32)], dur: f32, ground_rate: f32, air_rate: f32, most: f32) -> Self {
        let air: Vec<(f32, f32)> = stretches.iter().map(|&(a, b)| (a.rem_euclid(1.), (b - a).clamp(0., 1.))).filter(|&(_, len)| len > 1e-4).collect();
        let peak = air.iter().map(|&(_, len)| {
            let (long, own) = (len * dur / air_rate, len * dur / ground_rate);
            (GRAVITY / 8. * (long * long - own * own)).clamp(0., most)
        }).collect();
        Self { air, ground: ground_rate / dur, flight: air_rate / dur, peak }
    }
    fn stretch(&self, phase: f32) -> Option<(usize, f32)> {
        self.air.iter().enumerate().find_map(|(i, &(start, len))| {
            let into = (phase - start).rem_euclid(1.);
            (into < len - 1e-5).then_some((i, into))
        })
    }
    /// The phase `dt` seconds on; a step that crosses the edge of a stretch is split there.
    pub fn advance(&self, phase: f32, mut dt: f32) -> f32 {
        let mut at = phase.rem_euclid(1.);
        for _ in 0..16 {
            let (speed, to_edge) = match self.stretch(at) {
                Some((i, into)) => (self.flight, self.air[i].1 - into),
                None => (self.ground, self.air.iter().map(|&(start, _)| (start - at).rem_euclid(1.)).filter(|d| *d > 1e-5).fold(1., f32::min)),
            };
            if speed <= 0. || to_edge / speed >= dt {
                return (at + dt * speed).rem_euclid(1.);
            }
            dt -= to_edge / speed;
            at = (at + to_edge + 2e-5).rem_euclid(1.);
        }
        at
    }
    /// The extra rise at `phase`, metres.
    pub fn lift(&self, phase: f32) -> f32 {
        self.stretch(phase.rem_euclid(1.)).map_or(0., |(i, into)| {
            let u = into / self.air[i].1;
            4. * self.peak[i] * u * (1. - u)
        })
    }
}

/// A follower's hop (BUG-5e1a7b55).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Hopping {
    /// How high it has the model now, metres.
    pub lift: f32,
    /// Where along the way the hop in the air began, and the tiles it covers: both held till it lands.
    span: Option<(f32, u32)>,
    /// What is left of a hop that a stop cut short, on its way down.
    cut: f32,
}

impl Hopping {
    /// The height `dt` seconds on. `gone`: the tiles gone along the way in all; `tiles`: what a hop begun now covers. A hop begins
    /// where the model sets off; a stop brings it down over HOP_FALL_S, never in one frame.
    pub fn advance(&mut self, moving: bool, gone: f32, tiles: u32, dt: f32) -> f32 {
        let fall = HOP_M / HOP_FALL_S * dt;
        if !moving {
            self.span = None;
            self.lift = (self.lift - fall).max(0.);
            self.cut = self.lift;
            return self.lift;
        }
        let (mut from, mut long) = self.span.unwrap_or((gone, tiles.max(1)));
        if gone < from {
            from = gone;
        }
        while gone - from >= long as f32 {
            from += long as f32;
            long = tiles.max(1);
        }
        self.span = Some((from, long));
        self.cut = (self.cut - fall).max(0.);
        self.lift = (((gone - from) / long as f32 * std::f32::consts::PI).sin().max(0.) * HOP_M).max(self.cut);
        self.lift
    }
}

/// What one model plays while it moves: Idle (0), Walk (1) or Run (2) at a rate, chosen once for a movement.
#[derive(Clone, Debug, PartialEq)]
pub struct Mover {
    pub clip: usize,
    pub rate: f32,
    /// The walk's phase, 0 to 1, where the clip is a bound (and its curve's, where it has one).
    pub phase: f32,
    /// The bound being made, and the extra height it has the model at now.
    pub bound: Option<Bound>,
    pub lift: f32,
    pace: f32,
    quiet: f32,
}

impl Default for Mover {
    fn default() -> Self {
        Self { clip: 0, rate: 1., phase: 0., bound: None, lift: 0., pace: 0., quiet: f32::MAX }
    }
}

impl Mover {
    /// One frame of `dt` seconds. `going`: the model's drawn position is moving by the game's own movement (not a
    /// warp). `pace`: that movement's pace (None: not known, the last one stands, else a walking step's). Returns
    /// whether the clip changed (Idle to Walk or Run, Walk and Run, or back to Idle).
    pub fn advance(&mut self, dt: f32, going: bool, pace: Option<f32>, stride: [f32; 3]) -> bool {
        self.advance_edged(dt, going, pace, stride, [0.; 3])
    }
    /// `advance` for a model with written edges (`choose_edged`).
    pub fn advance_edged(&mut self, dt: f32, going: bool, pace: Option<f32>, stride: [f32; 3], edge: [f32; 3]) -> bool {
        self.advance_legs(dt, going, pace, &Legs { stride, edge, ..Legs::default() }, 1.)
    }
    /// One frame for a model whose clips are known (`plan`). `pace` is the movement's own; `speed` the game's, at which it is all seen
    /// (`dt` is the game's time already). The gait is that of what the eye sees: CYCLES_MAX holds in real time, also at fast forward.
    pub fn advance_legs(&mut self, dt: f32, going: bool, pace: Option<f32>, legs: &Legs, speed: f32) -> bool {
        self.quiet = if going { 0. } else { self.quiet + dt.max(0.) };
        let before = self.clip;
        if self.quiet >= GRACE_S {
            let lift = (self.lift - RISE_MOST / RISE_FALL_S * dt).max(0.);
            *self = Self { quiet: self.quiet, lift, ..Self::default() };
            return before != 0;
        }
        match pace.filter(|p| p.is_finite() && *p > 0.05) {
            Some(p) => self.pace = p,
            None if self.pace <= 0. => self.pace = TICKS_HZ / 16.,
            None => {}
        }
        let speed = if speed.is_finite() && speed > 0. { speed } else { 1. };
        let (seen, dt) = (self.pace * speed, dt / speed);
        let playing = (self.clip != 0).then_some(self.clip);
        let chosen = keep_or_choose_edged(legs.stride, legs.edge, seen, playing);
        if chosen.clip != before {
            self.phase = legs.start[chosen.clip];
        }
        self.clip = chosen.clip;
        self.bound = None;
        self.rate = match plan(legs, seen, playing) {
            Plan::Clip { rate, .. } => rate,
            Plan::Bound { clip, ground_rate, air_rate, .. } => {
                self.bound = legs.air.as_ref().map(|air| Bound::new(&air[clip], legs.dur[clip], ground_rate, air_rate, rise_most(seen, legs.held)));
                ground_rate
            }
            // (a hop is the caller's: it stands the model on its idle clip; one that does not plays the clip as before)
            Plan::Hop { .. } => chosen.rate,
        };
        match &self.bound {
            Some(b) => {
                self.phase = b.advance(self.phase, dt);
                // (a bound that begins mid-flight, a walk turning into a run, is come up to and not jumped to)
                self.lift = b.lift(self.phase).clamp(self.lift - LIFT_MOST_S * dt, self.lift + LIFT_MOST_S * dt);
            }
            None => {
                // the phase goes round as the clip plays it, so that a bound that begins takes the clip up where it is
                if self.clip != 0 && legs.dur[self.clip] > 0. {
                    self.phase = (self.phase + self.rate * dt / legs.dur[self.clip]).rem_euclid(1.);
                }
                self.lift = (self.lift - RISE_MOST / RISE_FALL_S * dt).max(0.);
            }
        }
        before != self.clip
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RED: [f32; 3] = [0., 1.125, 4.76];

    /// The curve a warped clip is played through: the cycle takes as long as before (the phase goes round at the rate over the clip's
    /// length), the clip's moments are visited in order and all of them, and a moment of the clip is found again at its own phase.
    #[test]
    fn a_warped_clip_goes_round_in_the_same_time_and_visits_the_clip_in_order() {
        // the first half of the cycle (planted) takes 0.7 of the phase for the first 0.5 of the clip, the swing the rest
        let w = Warp::new(1.2, vec![(0., 0.), (0.7, 0.5), (1., 1.)]).unwrap();
        assert!((w.clip_fraction(0.35) - 0.25).abs() < 1e-6 && (w.clip_fraction(0.7) - 0.5).abs() < 1e-6 && (w.clip_fraction(0.85) - 0.75).abs() < 1e-6);
        assert!((w.clip_fraction(1.35) - 0.25).abs() < 1e-5, "the walk goes round");
        // a walk at rate 2 over a clip of 1.2 s goes round in 0.6 s, warped or not
        let (mut phase, mut t, mut last) = (0f32, 0f32, 0f32);
        while phase < 0.999 && t < 3. {
            phase = w.advance(phase, 2., 0.01);
            t += 0.01;
            let f = w.clip_fraction(phase);
            assert!(f >= last - 1e-6 || phase < 0.02, "the clip only goes forward");
            last = f;
            if phase < 0.02 && t > 0.1 { break; }
        }
        assert!((t - 0.6).abs() < 0.02, "one cycle took {t} s");
        for f in [0., 0.1, 0.5, 0.9] {
            assert!((w.clip_fraction(w.phase_of(f)) - f).abs() < 1e-5, "{f}");
        }
        // a curve that is not one is not used: wrong ends, a knot going back, one too few, a clip without a length
        assert!(Warp::new(1., vec![(0., 0.), (1., 1.)]).is_none());
        assert!(Warp::new(1., vec![(0., 0.), (0.6, 0.5), (0.5, 0.7), (1., 1.)]).is_none());
        assert!(Warp::new(1., vec![(0.1, 0.), (0.5, 0.5), (1., 1.)]).is_none());
        assert!(Warp::new(0., vec![(0., 0.), (0.5, 0.5), (1., 1.)]).is_none());
    }

    #[test]
    fn a_walking_step_of_firered_plays_the_clip_whose_rate_is_inside_the_range() {
        // 16 ticks a tile: Walk would need 3.3, Run 0.78.
        let c = choose(RED, step_pace(1., 16));
        assert_eq!(c.clip, 2);
        assert!((c.rate - 0.78).abs() < 0.01 && !c.listed);
        // 32 ticks a tile (a slow walk): Walk 1.66, Run 0.39 -> Walk.
        assert_eq!(choose(RED, step_pace(1., 32)).clip, 1);
        // 8 ticks: Run at 1.57.
        let c = choose(RED, step_pace(1., 8));
        assert_eq!((c.clip, c.listed), (2, false));
    }

    #[test]
    fn neither_clip_inside_plays_the_nearer_at_its_true_rate_and_is_listed() {
        let c = choose([0., 1.0, 8.0], 3.73); // Walk 3.73, Run 0.47
        assert_eq!(c.clip, 2);
        assert!(c.listed && (c.rate - 0.466).abs() < 0.01, "{c:?}");
        let c = choose([0., 0.2, 0.4], 1.5); // 7.5 and 3.75: capped at the edge
        assert!(c.listed && c.rate == RATE_EDGE && c.clip == 2, "{c:?}");
    }

    /// foot-slide-rate: a Run clip whose true rate is above the edge (ariados: stride 1.515 against a run of 7.466, 4.93x) is played at its
    /// true rate when the importer wrote an edge for it, up to that edge; without one it is capped at RATE_EDGE as before.
    #[test]
    fn a_clip_with_a_written_edge_is_played_at_its_true_rate_up_to_it_and_one_without_is_capped_as_before() {
        let run = step_pace(1., 8);
        let stride = [0., 0., 1.515];
        let c = choose_edged(stride, [0., 0., 4.95], run);
        assert!(c.listed && c.clip == 2 && (c.rate - run / 1.515).abs() < 1e-4, "{c:?}");
        let c = choose_edged([0., 0., 0.5], [0., 0., 4.95], run); // 14.9x: held at the written edge
        assert!(c.listed && c.clip == 2 && c.rate == 4.95, "{c:?}");
        for edge in [[0.; 3], [0., 0., 2.0], [0., 0., f32::NAN], [0., 0., -1.]] {
            let c = choose_edged(stride, edge, run);
            assert!(c.listed && c.clip == 2 && c.rate == RATE_EDGE, "{edge:?}: {c:?}");
        }
        // a clip inside the usual range is played as before, edge or not
        assert_eq!(choose_edged(RED, [0., 0., 4.95], step_pace(1., 8)), choose(RED, step_pace(1., 8)));
        // the edge belongs to its own clip: Walk's edge does not lift Run's cap
        let c = choose_edged(stride, [0., 4.95, 0.], run);
        assert!(c.rate == RATE_EDGE, "{c:?}");
    }

    /// foot-hop: a model with a written `hop_over` hops (the standing clip, lifted) at that pace and above it, and plays its clip below it; one
    /// without (0), a pace not known and a pace that is not a number never hop.
    #[test]
    fn a_follower_hops_at_its_written_pace_and_above_and_plays_its_clip_below() {
        let (walk, run) = (step_pace(1., 16), step_pace(1., 8));
        assert!(hops(walk, Some(walk)) && hops(walk, Some(run)), "nincada-like: hop at a walk and at a run");
        assert!(!hops(run, Some(walk)) && hops(run, Some(run)), "trapinch-like: its clip at a walk, the hop at a run");
        assert!(!hops(0., Some(walk)) && !hops(0., Some(run)), "a model with no hop_over plays its clip");
        assert!(!hops(walk, None) && !hops(walk, Some(f32::NAN)) && !hops(f32::NAN, Some(run)) && !hops(-1., Some(run)));
        assert!(hops(7.466, Some(step_pace(1., 8))), "the pace of a run of 8 ticks reaches a hop_over written from it (float noise)");
    }

    #[test]
    fn a_model_without_stride_speeds_plays_walk_at_rate_one_and_nothing_divides_by_zero() {
        assert_eq!(choose([0.; 3], 3.7), Choice { clip: 1, rate: 1., listed: false });
        assert_eq!(choose(RED, 0.).clip, 2);
        assert!(choose([0., 0., 1.0], f32::NAN).rate.is_finite());
    }

    /// A person's three tile steps in a row (16 ticks each, the frames between the simulation's ticks drawn too): one
    /// Run clip the whole way, never restarted or swapped, then Idle after the grace.
    #[test]
    fn three_steps_in_a_row_are_one_clip_and_the_player_changes_only_with_his_running_state() {
        let mut m = Mover::default();
        let dt = 1. / 144.;
        let mut changes = Vec::new();
        let mut t = 0.;
        // 3 steps = 48 ticks = 0.8 s of moving; frames between ticks have no new position.
        while t < 0.8 {
            let tick_frame = ((t * TICKS_HZ) as u32) != (((t - dt).max(0.) * TICKS_HZ) as u32);
            if m.advance(dt, tick_frame || t < dt, Some(step_pace(1., 16)), RED) {
                changes.push((t, m.clip));
            }
            t += dt;
        }
        assert_eq!(changes.len(), 1, "one start and no swap: {changes:?}");
        assert_eq!(m.clip, 2);
        let mut stopped = None;
        for i in 0..40 {
            if m.advance(dt, false, None, RED) {
                stopped = Some(i);
            }
        }
        assert!(stopped.is_some() && m.clip == 0, "it ends once the grace is over");
        // The player: walks (16 ticks), then runs (8 ticks), then walks again, without a gap between the steps.
        let mut p = Mover::default();
        let mut clips = Vec::new();
        for pace in [step_pace(1., 16), step_pace(1., 8), step_pace(1., 16)] {
            for _ in 0..30 {
                p.advance(dt, true, Some(pace), RED);
            }
            clips.push((p.clip, (p.rate * 100.).round() as i32));
        }
        assert_eq!(clips, vec![(2, 78), (2, 157), (2, 78)], "the same clip: only the rate follows his running state");
        // A model whose Walk clip suits walking pace (Walk 3.0, Run 9.0): his walk is Walk, his run is Run, and when he
        // slows to a walk again Run's rate is outside the range, so Walk is chosen again.
        let slow_stepper = [0., 3.0, 9.0];
        let mut p = Mover::default();
        let mut seen = Vec::new();
        for pace in [step_pace(1., 16), step_pace(1., 16), step_pace(1., 8), step_pace(1., 8), step_pace(1., 16)] {
            for _ in 0..10 {
                p.advance(dt, true, Some(pace), slow_stepper);
            }
            seen.push(p.clip);
        }
        assert_eq!(seen, vec![1, 1, 2, 2, 1], "Walk to Run only at the run's own step");
    }

    /// RED's stride speeds with the free-moving stick at the edge of the range (pace 2.81 tiles/s is Walk 2.5x and Run
    /// 0.6x): a wobble there keeps the clip that is playing, in either direction.
    #[test]
    fn a_stick_wobbling_at_the_edge_of_the_range_does_not_swap_the_clip() {
        for start_pace in [2.3, 4.0] {
            let mut m = Mover::default();
            let dt = 1. / 120.;
            m.advance(dt, true, Some(start_pace), RED);
            let first = m.clip;
            let mut swaps = 0;
            for i in 0..200 {
                let pace = 2.81 + 0.15 * ((i as f32) * 0.9).sin();
                if m.advance(dt, true, Some(pace), RED) {
                    swaps += 1;
                }
            }
            assert_eq!(swaps, 0, "started with clip {first}");
        }
    }

    #[test]
    fn real_tile_steps_of_an_actor_make_one_continuous_movement() {
        use crate::actors::{Actors, Around, Data};
        use crate::field::Data as Scripts;
        use crate::World;
        let (data, scripts) = (Data::source(), Scripts::source());
        let mut world = World::load(&crate::game_data("world.json")).unwrap();
        let mut actors = Actors::default();
        actors.load_fixture(&data, "pallet", &mut world);
        let mut game = crate::Game::new(&world, "pallet");
        let id = 2u16;
        actors.approach(id, 3);
        let around = Around { world: &world, frozen: true, selected: 0 };
        let mut m = Mover::default();
        let mut starts = 0;
        let mut ticks = 0;
        let mut last = actors.displayed(id).map(|d| d.0);
        for _ in 0..200 {
            actors.tick(&scripts, &mut game, &around).unwrap();
            ticks += 1;
            let now = actors.displayed(id).map(|d| d.0);
            let going = now != last;
            last = now;
            // two frames are drawn for every simulation tick at 120 Hz
            for _ in 0..2 {
                if m.advance(1. / 120., going, actors.pace(id), RED) && m.clip != 0 {
                    starts += 1;
                }
            }
            if actors.finished(id) && m.clip == 0 {
                break;
            }
        }
        assert!(ticks > 40, "three steps take 48 ticks at least: {ticks}");
        assert_eq!(starts, 1, "three steps in a row start the movement once");
    }
    fn run_pace() -> f32 { step_pace(1., 8) }
    fn walk_pace() -> f32 { step_pace(1., 16) }

    /// A kind with one walking clip (Run), its air one stretch of `air` of the cycle from 0.1.
    fn legs(dur: f32, v: f32, air: f32, measured: bool) -> Legs {
        let stretches = if air > 0. { vec![(0.1, 0.1 + air)] } else { vec![] };
        Legs { stride: [0., 0., v], dur: [0., 0., dur], measured: [false, false, measured], air: Some([vec![], vec![], stretches]), ..Legs::default() }
    }

    fn bound(p: Plan) -> (f32, f32, f32) {
        match p {
            Plan::Bound { clip: 2, ground_rate, air_rate, period } => (ground_rate, air_rate, period),
            other => panic!("not a bound: {other:?}"),
        }
    }

    fn near(a: f32, b: f32) -> bool { (a - b).abs() < 0.002 }

    /// BUG-5e1a7b55: no walking clip goes round more than 3 times a second; the foot stands while it is down, the flight is longer.
    /// (The clip numbers are made up in the shape of a short-legged, a middling and a long-legged kind.)
    #[test]
    fn a_short_stride_bounds_at_the_cap_and_a_long_one_plays_as_before() {
        // (these numbers are a cap of 4.5's)
        let plan = |legs: &Legs, pace: f32, playing: Option<usize>| plan_at(4.5, legs, pace, playing);
        let hop_tiles = |pace: f32| hop_tiles_at(4.5, pace);
        let short = legs(0.3333, 1.8881, 0.725, true);
        let (ground, air, period) = bound(plan(&short, walk_pace(), None));
        assert!(near(ground, 1.9771) && near(air, 1.374) && near(period, 0.2222), "{ground} {air} {period}");
        let (ground, air, _) = bound(plan(&short, run_pace(), None));
        assert!(near(ground, 3.9542) && near(air, 1.214), "no 3.0 cap on the part with the foot down: {ground} {air}");
        let hopper = Legs { hop_over: run_pace(), ..legs(0.3667, 1.2608, 0.4583, true) };
        let (ground, air, _) = bound(plan(&hopper, walk_pace(), None));
        assert!(near(ground, 2.9608) && near(air, 1.0835), "{ground} {air}");
        let (ground, air, _) = bound(plan(&hopper, run_pace(), None));
        assert!(near(ground, 5.9216) && near(air, 0.891), "the bound wins over hop_over: {ground} {air}");
        let middling = legs(0.4, 2.7763, 0.39, true);
        assert!(matches!(plan(&middling, walk_pace(), None), Plan::Clip { clip: 2, rate } if near(rate, 1.3446)), "3.36 cycles: unchanged");
        let (ground, ..) = bound(plan(&middling, run_pace(), None));
        assert!(near(ground, 2.6892));
        let long = legs(0.5, 3.4872, 0.43, true);
        for (pace, rate) in [(walk_pace(), 1.0705), (run_pace(), 2.1410)] {
            assert!(matches!(plan(&long, pace, None), Plan::Clip { rate: r, .. } if near(r, rate)), "{:?}", plan(&long, pace, None));
        }
        let flat = legs(0.4, 1.7956, 0., true);
        assert_eq!(plan(&flat, walk_pace(), None), Plan::Hop { tiles: 1 }, "a foot always down: the plain hop");
        assert_eq!(plan(&flat, run_pace(), None), Plan::Hop { tiles: 2 });
        let crawler = legs(0.5, 1.287, 0., false);
        assert!(matches!(plan(&crawler, walk_pace(), None), Plan::Clip { clip: 2, rate } if near(rate, 2.25)), "no foot to slide: the rate is capped");
        assert_eq!(plan(&legs(0.3, 1.0, 0.2, true), run_pace(), None), Plan::Hop { tiles: 2 }, "the air part would crawl");
        assert_eq!(plan(&legs(1.0, 0.434, 0.63, true), run_pace(), None), Plan::Hop { tiles: 2 }, "the ground part would race");
        assert_eq!((hop_tiles(4.5), hop_tiles(4.51), hop_tiles(9.1)), (1, 2, 3));
        // an import from before clip_air and clip_s: today's clip and rate
        for (pace, rate) in [(walk_pace(), 1.977), (run_pace(), 3.0)] {
            let old = Legs { air: None, ..legs(0.3333, 1.8881, 0.725, true) };
            assert!(matches!(plan(&old, pace, None), Plan::Clip { clip: 2, rate: r } if near(r, rate)), "{:?}", plan(&old, pace, None));
        }
    }

    #[test]
    fn one_bound_takes_the_cap_s_time_and_rises_by_gravity_s_height() {
        // (these numbers are a cap of 4.5's)
        let plan = |legs: &Legs, pace: f32, playing: Option<usize>| plan_at(4.5, legs, pace, playing);
        let (dt, dur) = (1. / 144., 0.3333);
        for (pace, high) in [(walk_pace(), 0.0196), (run_pace(), 0.0440)] {
            let (ground, air, _) = bound(plan(&legs(dur, 1.8881, 0.725, true), pace, None));
            let b = Bound::new(&[(0.1, 0.825)], dur, ground, air, rise_most(pace, false));
            assert!(near(b.lift(0.4625), high), "{} for {high}", b.lift(0.4625));
            for p in [0., 0.05, 0.1, 0.825, 0.9] {
                assert!(b.lift(p).abs() < 1e-4, "on the ground at {p}: {}", b.lift(p));
            }
        }
        let (ground, air, _) = bound(plan(&legs(dur, 1.8881, 0.725, true), walk_pace(), None));
        let b = Bound::new(&[(0.1, 0.825)], dur, ground, air, RISE_MOST);
        let (mut phase, mut t, mut up, mut last) = (0f32, 0f32, 0f32, 0f32);
        loop {
            let next = b.advance(phase, dt);
            t += dt;
            if (0.1..0.825).contains(&next) { up += dt; }
            if next < last { break; }
            (phase, last) = (next, next);
            assert!(t < 1., "it never comes round");
        }
        assert!((t - 0.2222).abs() <= dt + 1e-4, "one bound took {t} s");
        assert!((up - 0.1759).abs() <= 2. * dt && (t - up - 0.0464).abs() <= 2. * dt, "{up} of {t}");
        // twice the step, half the frames to the same phase
        assert!(near(b.advance(b.advance(0., dt), dt), b.advance(0., 2. * dt)));
        // two stretches of 0.34 (a two-legged run): each its own short flight
        let two = legs(0.6667, 1.931, 0., true);
        let two = Legs { air: Some([vec![], vec![], vec![(0.1, 0.44), (0.6, 0.94)]]), ..two };
        let (ground, air, _) = bound(plan(&two, run_pace(), None));
        let b = Bound::new(&[(0.1, 0.44), (0.6, 0.94)], 0.6667, ground, air, RISE_EVER);
        assert!(near(b.lift(0.27), 0.0044) && near(b.lift(0.77), 0.0044) && b.lift(0.52).abs() < 1e-4);
        // a stretch that goes past the clip's end
        let b = Bound::new(&[(0.9, 1.15)], 0.5, 2., 1., RISE_EVER);
        assert!(b.lift(0.025) > 0. && b.lift(0.5).abs() < 1e-6 && near(b.lift(0.95), b.lift(0.1)));
    }

    #[test]
    fn a_hop_spans_two_tiles_at_a_run_and_lands_softly() {
        let dt = 1. / 60.;
        let mut h = Hopping::default();
        assert!(h.advance(true, 0., 2, dt).abs() < 1e-5);
        assert!(near(h.advance(true, 1., 2, dt), HOP_M), "the top is a tile in");
        assert!(h.advance(true, 2., 2, dt).abs() < 1e-5, "down two tiles on");
        let (mut up, mut t) = (h.advance(true, 3., 2, dt), 0.);
        while up > 0. {
            let next = h.advance(false, 3., 2, dt);
            assert!(up - next <= 0.04, "it drops {} in one frame", up - next);
            up = next;
            t += dt;
        }
        assert!(t <= 0.10 + dt, "{t} s to come down");
    }

    /// A hop begins where the follower sets off, not where the trail's whole distance would have it (Fixer 5's find): read from the
    /// whole distance, one setting off from an odd tile, or going from a walk to a run half way up, jumped 18 cm in one frame.
    #[test]
    fn a_hop_starts_where_it_starts_and_keeps_its_length_till_it_lands() {
        let dt = 1. / 60.;
        let mut h = Hopping::default();
        assert!(h.advance(true, 1., 2, dt).abs() < 1e-5, "setting off from an odd tile starts on the ground");
        assert!(near(h.advance(true, 2., 2, dt), HOP_M));
        // a walk's hop, half way up when he breaks into a run
        let mut h = Hopping::default();
        h.advance(true, 0., 1, dt);
        let top = h.advance(true, 0.5, 1, dt);
        assert!(near(top, HOP_M));
        assert!(top - h.advance(true, 0.52, 2, dt) <= 0.01, "the hop in the air keeps its one tile");
        assert!(h.advance(true, 1., 2, dt).abs() < 1e-5, "it lands where it would have");
        assert!(near(h.advance(true, 2., 2, dt), HOP_M), "the next one is a run's, two tiles");
        // stopped for one frame and off again: what is left of the hop comes down, the new one starts under it
        let stopped = h.advance(false, 2., 2, dt);
        assert!(stopped - h.advance(true, 2.06, 2, dt) <= 0.04, "it drops in one frame");
        // a run at sixty frames a second, a stop and a walk: never more than 4 cm in a frame
        let (mut h, mut gone, mut last) = (Hopping::default(), 7.3, 0.);
        for n in 0..240 {
            let (moving, step, tiles) = match n { 0..=99 => (true, run_pace() * dt, 2), 100..=104 => (false, 0., 2), _ => (true, walk_pace() * dt, 1) };
            gone += step;
            let now = h.advance(moving, gone, tiles, dt);
            assert!((now - last).abs() <= 0.04, "frame {n}: {last} to {now}");
            last = now;
        }
    }

    /// PIKACHU at game speed 1, the walk the owner approved (D-1800, "Now is perfect"), by his made clips: he bounds on his RUN clip at
    /// both paces, three times a second, the foot standing while down, with the leap of the film he saw: 6.2 cm at both (gravity asks 7.4
    /// at a walk, 10.7 at a run).
    #[test]
    fn pikachu_at_game_speed_one_bounds_three_times_a_second() {
        let legs = Legs {
            stride: [0., 0.7237, 1.8881],
            dur: [0., 1., 0.3333],
            measured: [false, true, true],
            air: Some([vec![], vec![], vec![(0.1167, 0.7083)]]),
            held: true,
            ..Legs::default()
        };
        for (pace, ground, up, leap) in [(walk_pace(), 1.977, 0.746, 0.062), (run_pace(), 3.954, 0.660, 0.062)] {
            let Plan::Bound { clip, ground_rate, air_rate, period } = plan(&legs, pace, None) else { panic!("no bound at {pace}") };
            assert_eq!(clip, 2, "the run clip");
            assert!((ground_rate - ground).abs() < 0.01 && (air_rate - up).abs() < 0.01, "{ground_rate} {air_rate}");
            assert!((period - 1. / 3.).abs() < 1e-4, "{period}");
            let (mut m, mut rounds, mut was, mut top) = (Mover::default(), 0, 0., 0f32);
            for _ in 0..288 {
                m.advance_legs(1. / 144., true, Some(pace), &legs, 1.);
                rounds += usize::from(m.phase < was);
                was = m.phase;
                top = top.max(m.lift);
            }
            assert!((5..=6).contains(&rounds), "{rounds} rounds in two seconds");
            assert!((top - leap).abs() < 0.003, "a leap of {top} for {leap}");
            // and the film's stop: the rise left over goes at 6.2 cm in 0.15 s, no faster
            m.lift = 0.062;
            m.quiet = 1.;
            m.advance_legs(1. / 144., false, None, &legs, 1.);
            assert!((0.062 - m.lift - 0.062 / 0.15 / 144.).abs() < 1e-5, "fell to {}", m.lift);
        }
    }
    /// At a run a kind the owner has not seen takes the time its rise and fall take (two of the tallest leapers, by their made clips).
    #[test]
    fn a_run_s_flight_takes_the_time_its_rise_and_fall_take() {
        for (dur, stride, from, to, leap) in [(0.3, 1.3648, 0.0417, 0.8, 0.124), (0.3333, 1.1069, 0.1333, 0.7333, 0.119)] {
            let legs = Legs { stride: [0., 0., stride], dur: [0., 0., dur], measured: [false, false, true], air: Some([vec![], vec![], vec![(from, to)]]), ..Legs::default() };
            let Plan::Bound { ground_rate, air_rate, .. } = plan(&legs, run_pace(), None) else { panic!("{stride}: no bound") };
            let top = Bound::new(&[(from, to)], dur, ground_rate, air_rate, rise_most(run_pace(), false)).lift((from + to) / 2.);
            assert!((top - leap).abs() < 0.002, "{stride}: a leap of {top}");
            // the clip's own rise in that time, and the bound's: the whole fall takes the flight's time
            let (long, own) = ((to - from) * dur / air_rate, (to - from) * dur / ground_rate);
            assert!(((8. * (9.81 * own * own / 8. + top) / 9.81).sqrt() - long).abs() < 0.005, "{stride}: {long}");
        }
    }
    /// Fast forward: what is seen in a real second still goes round no more than CYCLES_MAX times, for a clip and for a bound.
    #[test]
    fn the_cap_holds_in_real_time_at_fast_forward() {
        let short = legs(0.3333, 1.8881, 0.725, true);
        for speed in [1., 2., 4.] {
            let mut m = Mover::default();
            let (mut rounds, mut was) = (0, 0.);
            for _ in 0..60 {
                // a frame of 1/60 real second is `speed` of them in the game
                m.advance_legs(speed / 60., true, Some(walk_pace()), &short, speed);
                if m.phase < was {
                    rounds += 1;
                }
                was = m.phase;
            }
            assert!(rounds as f32 <= CYCLES_MAX + 0.5, "speed {speed}: {rounds} rounds in a real second");
            // (a bound's `rate` is its ground part's alone, faster than its cycle: the cycle's time is what the cap holds)
            let cycles = match plan(&short, walk_pace() * speed, Some(2)) {
                Plan::Bound { period, .. } => 1. / period,
                Plan::Clip { rate, .. } => rate / short.dur[2],
                Plan::Hop { .. } => 0.,
            };
            assert!(cycles <= CYCLES_MAX + 0.01, "speed {speed}: {cycles} cycles a real second");
        }
    }
    /// The extra rise is what gravity asks, held at the leap of the film the owner called right (6.2 cm).
    #[test]
    fn the_rise_is_held_at_the_film_s_leap_and_the_importer_holds_the_same_cap() {
        assert_eq!(RISE_MOST, 0.062);
        let importer = include_str!("../tools/letsgo/stride_speed.py").replace('\r', "");
        assert!(importer.contains(&format!("\nCYCLES_MAX = {CYCLES_MAX:?}\n")), "stride_speed.py's cap is not {CYCLES_MAX}");
    }

    /// D-1800 ("make sure other pkmn don't have walk animation issues"): going from a walk to a run half way through a cycle, a kind that
    /// plays its clip at the walk and bounds at the run took the bound's height in one frame.
    #[test]
    fn a_pace_change_never_moves_the_body_more_than_four_centimetres_in_a_frame() {
        let dt = 1. / 60.;
        let long_flight = Legs { air: Some([vec![], vec![], vec![(0.1, 0.9)]]), ..legs(0.5, 2.5, 0., true) };
        for turn in 0..40 {
            let (mut m, mut last) = (Mover::default(), 0f32);
            for n in 0..120 {
                if n == 30 {
                    // the walk's own clip went round as it played: the bound takes it up where it is
                    let at = (30. * dt * walk_pace() / 2.5 / 0.5).rem_euclid(1.);
                    assert!(near(m.phase, at), "{} for {at}", m.phase);
                }
                let pace = if (30 + turn..90).contains(&n) { run_pace() } else { walk_pace() };
                m.advance_legs(dt, true, Some(pace), &long_flight, 1.);
                assert!((m.lift - last).abs() <= 0.04, "turn {turn}, frame {n}: {last} to {}", m.lift);
                last = m.lift;
            }
        }
    }

    /// A walking model whose plan is a bound: in one second it goes round 4 or 5 times, never 6, and its lift dies when it stops.
    #[test]
    fn a_model_with_air_in_its_run_goes_round_at_the_cap() {
        let short = legs(0.3333, 1.8881, 0.725, true);
        let mut m = Mover::default();
        let (dt, mut rounds, mut last, mut top) = (1. / 144., 0, 0f32, 0f32);
        for _ in 0..144 {
            m.advance_legs(dt, true, Some(walk_pace()), &short, 1.);
            rounds += usize::from(m.phase < last);
            last = m.phase;
            top = top.max(m.lift);
        }
        assert!((rounds as f32 - CYCLES_MAX).abs() <= 1. && rounds as f32 <= CYCLES_MAX + 0.5, "{rounds} rounds in a second");
        // the height gravity asks for the flight the cap leaves over the clip's own, up to the bound
        let (up, own) = (1. / CYCLES_MAX - 0.275 * 0.3333 / 1.9771, 0.725 * 0.3333 / 1.9771);
        assert!(near(top, (9.81 / 8. * (up * up - own * own)).min(RISE_MOST)), "{top}");
        m.phase = 0.4625;
        for _ in 0..30 {
            m.advance_legs(dt, false, None, &short, 1.);
        }
        assert_eq!((m.clip, m.lift), (0, 0.), "down and standing");
    }

    /// Every kind of the made manifest on this machine keeps the cap and the planted foot (skipped where none is made).
    #[test]
    fn the_made_kinds_keep_the_cap_and_the_planted_foot() {
        let path = std::env::var("FR3D_MODELS_MANIFEST").unwrap_or_else(|_| concat!(env!("CARGO_MANIFEST_DIR"), "/assets/models/slice-models.json").to_string());
        let Ok(text) = std::fs::read_to_string(&path) else { return };
        let rows: Vec<serde_json::Value> = serde_json::from_str(&text).unwrap();
        let three = |v: &serde_json::Value| -> [f32; 3] { std::array::from_fn(|i| v[i].as_f64().unwrap_or(0.).max(0.) as f32) };
        for row in rows.iter().filter(|r| r["dex"].as_u64().is_some_and(|d| (1..=151).contains(&d)) && r["clip_s"].is_array()) {
            let measured = three(&row["stride_speed"]);
            let recorded = three(&row["clip_speed"]);
            let dur = three(&row["clip_s"]);
            let stretches = |i: usize| -> Vec<(f32, f32)> {
                row["clip_air"][i].as_array().into_iter().flatten().map(|s| (s[0].as_f64().unwrap() as f32, s[1].as_f64().unwrap() as f32)).collect()
            };
            let legs = Legs {
                stride: std::array::from_fn(|i| if measured[i] > 0. { measured[i] } else { recorded[i] }),
                edge: three(&row["clip_rate"]),
                hop_over: row["hop_over"].as_f64().unwrap_or(0.) as f32,
                dur,
                measured: measured.map(|v| v > 0.),
                air: row["clip_air"].is_array().then(|| [vec![], stretches(1), stretches(2)]),
                held: row["key"].as_str() == Some("pikachu"),
                ..Legs::default()
            };
            let key = row["key"].as_str().unwrap_or("?");
            for pace in [walk_pace(), run_pace()] {
                match plan(&legs, pace, None) {
                    Plan::Clip { clip, rate } => {
                        assert!(dur[clip] <= 0. || rate / dur[clip] <= CYCLES_MAX + 0.01, "{key} goes round {} a second", rate / dur[clip]);
                    }
                    Plan::Bound { clip, ground_rate, air_rate, period } => {
                        assert!(1. / period <= CYCLES_MAX + 0.01, "{key}");
                        assert!(near(ground_rate, pace / legs.stride[clip]), "{key}: the planted foot stands");
                        assert!(air_rate >= AIR_RATE_MIN && ground_rate <= GROUND_RATE_MAX + 1e-3, "{key}: {air_rate} {ground_rate}");
                        let b = Bound::new(&legs.air.as_ref().unwrap()[clip], dur[clip], ground_rate, air_rate, rise_most(pace, legs.held));
                        assert!((0..100).all(|k| b.lift(k as f32 / 100.) <= rise_most(pace, legs.held)), "{key} leaps too high");
                    }
                    Plan::Hop { tiles } => assert!(pace / tiles as f32 <= CYCLES_MAX + 0.01, "{key} hops too often"),
                }
            }
            // walking, running and walking again: the body (the bound's rise and the hop) never moves 4.5 cm in one frame
            let dt = 1. / 60.;
            let (mut m, mut hop, mut gone, mut last) = (Mover::default(), Hopping::default(), 0f32, 0f32);
            for n in 0..240 {
                let pace = if (67..150).contains(&n) { run_pace() } else { walk_pace() };
                gone += pace * dt;
                m.advance_legs(dt, true, Some(pace), &legs, 1.);
                let up = m.lift + hop.advance(matches!(plan(&legs, pace, None), Plan::Hop { .. }), gone, hop_tiles(pace), dt);
                assert!((up - last).abs() <= 0.045, "{key}, frame {n}: {last} to {up}");
                last = up;
            }
        }
    }
}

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

/// What one model plays while it moves: Idle (0), Walk (1) or Run (2) at a rate, chosen once for a movement.
#[derive(Clone, Debug, PartialEq)]
pub struct Mover {
    pub clip: usize,
    pub rate: f32,
    pace: f32,
    quiet: f32,
}

impl Default for Mover {
    fn default() -> Self {
        Self { clip: 0, rate: 1., pace: 0., quiet: f32::MAX }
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
        self.quiet = if going { 0. } else { self.quiet + dt.max(0.) };
        let before = self.clip;
        if self.quiet >= GRACE_S {
            *self = Self { quiet: self.quiet, ..Self::default() };
            return before != 0;
        }
        match pace.filter(|p| p.is_finite() && *p > 0.05) {
            Some(p) => self.pace = p,
            None if self.pace <= 0. => self.pace = TICKS_HZ / 16.,
            None => {}
        }
        let c = keep_or_choose_edged(stride, edge, self.pace, (self.clip != 0).then_some(self.clip));
        self.clip = c.clip;
        self.rate = c.rate;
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
}

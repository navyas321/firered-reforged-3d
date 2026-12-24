//! The battle camera's rules that need no scene (design BATTLE-CAMERA-MOTION.md, BC-1 to BC-7): the idle arc's angle and speed, and
//! which runs hold it still. The stage's own geometry (the table of distances, the view at an angle) is in battle_stage.rs.
use std::f32::consts::PI;

/// The far end of the arc in a single battle, in degrees (BC-1).
pub const ARC_FAR_SINGLE: f32 = 36.;
/// The far end of the arc in a double (BC-26, D8).
pub const ARC_FAR_DOUBLE: f32 = 16.;
/// The distance table's step (BC-3), in degrees.
pub const ARC_STEP: f32 = 2.;
/// Under this the arc is not worth having: the distance breathes instead (BC-4).
pub const ARC_LEAST: f32 = 6.;
/// The eye rises this much by the far end, eased (BC-1), in metres.
pub const ARC_RISE: f32 = 0.3;
/// The turn never goes faster than this while the game waits (BC-2, D3), degrees a second.
pub const ARC_MAX_SPEED: f32 = 3.;
/// The eye never moves faster than this while the game waits (BC-2, BC-29 (3)), metres a second.
pub const EYE_SPEED_MAX: f32 = 0.4;
/// A long arc takes this many seconds out (and as many back); a shorter one takes proportionally less, never under `ARC_HALF_LEAST` (BC-2).
const ARC_HALF_FULL: f32 = 20.;
const ARC_HALF_LEAST: f32 = 10.;
/// The arc's clock eases from zero to full speed over this long when it starts again (BC-5).
pub const ARC_EASE_IN_SECS: f32 = 2.;
/// With no arc the distance breathes by this much (BC-4) over `BREATH_SECS`.
pub const BREATH: f32 = 0.03;
pub const BREATH_SECS: f32 = 16.;

/// The seconds the arc takes from home to its far end (BC-2).
pub fn half_secs(far: f32) -> f32 {
    (ARC_HALF_FULL * far / ARC_FAR_SINGLE).max(ARC_HALF_LEAST)
}

/// The arc's angle in degrees, `t` seconds of its own clock in: out and back, eased at both ends (BC-2). 0 is home.
pub fn arc_degrees(t: f32, far: f32) -> f32 {
    far * 0.5 * (1. - (PI * t / half_secs(far)).cos())
}

/// The eye's rise at an angle (BC-1): 0 at home, `ARC_RISE` at the arc's range, eased.
pub fn arc_rise(degrees: f32, range: f32) -> f32 {
    ARC_RISE * 0.5 * (1. - (PI * (degrees / range.max(1.)).clamp(0., 1.)).cos())
}

/// How far the arc may go (BC-4): the last sample from home on, in steps of `ARC_STEP`, up to which every sample is `ok`; 0 when that is
/// under `ARC_LEAST`.
pub fn far_end(max: f32, ok: impl Fn(f32) -> bool) -> f32 {
    let mut far = 0.;
    let mut at = ARC_STEP;
    while at <= max + 1e-3 && ok(at) {
        far = at;
        at += ARC_STEP;
    }
    if far < ARC_LEAST { 0. } else { far }
}

/// Every entry raised to the largest of its neighbours (BC-3), so a straight line between two entries is never nearer than the nearer
/// of them needs.
pub fn raise_to_neighbours(d: &[f32]) -> Vec<f32> {
    (0..d.len()).map(|i| d[i.saturating_sub(1)..(i + 2).min(d.len())].iter().copied().fold(f32::MIN, f32::max)).collect()
}

/// The distance at an angle by straight-line interpolation of a table taken every `ARC_STEP` degrees.
pub fn table_at(d: &[f32], degrees: f32) -> f32 {
    if d.is_empty() {
        return 1.;
    }
    let x = (degrees / ARC_STEP).clamp(0., (d.len() - 1) as f32);
    let (i, f) = (x.floor() as usize, x.fract());
    d[i] * (1. - f) + d[(i + 1).min(d.len() - 1)] * f
}

/// BC-7: a still picture is taken at home. Capture runs and every hidden run (the smokes, the pictures) hold the arc at home unless the
/// run asks for it (`--battle-arc-run`), or for a place (`--battle-arc-at <degrees>`).
pub fn holds_at_home(args: &[String]) -> bool {
    let hidden = args.iter().any(|a| a == "--capture" || a.ends_with("-smoke") || a.starts_with("--battle-looks-") || a.starts_with("--battle-flow-"));
    hidden && !args.iter().any(|a| a == "--battle-arc-run")
}

/// `--battle-arc-at <degrees>`: the place the arc is held at.
pub fn pinned(args: &[String]) -> Option<f32> {
    args.iter().position(|a| a == "--battle-arc-at").and_then(|i| args.get(i + 1)).and_then(|v| v.parse::<f32>().ok()).filter(|d| d.is_finite() && *d >= 0.)
}

/// `--battle-keep-wide`: the reel's battle takes keep the wide view through an attack (every attack otherwise cuts to the side view from behind the
/// attacker, which shows RED's back and can cut the target), so attacker and target both stand whole in the one pinned view.
pub fn keeps_wide(args: &[String]) -> bool {
    args.iter().any(|a| a == "--battle-keep-wide")
}

/// Where a pinned arc stands: the pin, held to the arc's far end (the last place where every battler is whole and nothing stands between the eye and one).
pub fn pinned_place(pin: f32, far: f32) -> f32 {
    pin.min(far)
}

/// The six kinds of camera move in a look (BC-9).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Class {
    /// Weather, a hazard, a blast: the view rises and draws back.
    Field,
    /// A move on the user alone: a slow turn round it.
    SelfView,
    /// The user runs in: the camera runs in with it.
    Contact,
    /// A beam, a stream, a wave, a sound: the arc runs faster beside it.
    Stream,
    /// A shot that goes from the user to the target: the camera follows it.
    Travel,
    /// Everything else: the wide view leans in on the target.
    Target,
}

/// The class of a look by rule (BC-9), the first that matches: Field by recipe; Self (the move is on the user, or the row's camera is
/// "user"); Contact (the body lunges); Stream; Travel; else Target. None for a recipe the rules do not name (the test names every one the
/// rows have).
pub fn class_of(recipe: &str, body: &str, view: &str, at_self: bool) -> Option<Class> {
    const FIELD: [&str; 3] = ["weather", "hazard", "blast"];
    const STREAM: [&str; 4] = ["beam", "stream", "wave", "sound"];
    const TRAVEL: [&str; 3] = ["projectile", "rise", "drain"];
    const TARGET: [&str; 16] = ["aura", "bind", "bite", "bolt", "burst", "cloud", "fall", "heal", "kick", "protect", "punch", "screen", "slice", "stat_down", "stat_up", "strike"];
    if !(FIELD.contains(&recipe) || STREAM.contains(&recipe) || TRAVEL.contains(&recipe) || TARGET.contains(&recipe)) {
        return None;
    }
    Some(if FIELD.contains(&recipe) {
        Class::Field
    } else if at_self || view == "user" {
        Class::SelfView
    } else if body == "lunge" {
        Class::Contact
    } else if STREAM.contains(&recipe) {
        Class::Stream
    } else if TRAVEL.contains(&recipe) {
        Class::Travel
    } else {
        Class::Target
    })
}

pub fn smoothstep(x: f32) -> f32 {
    let x = x.clamp(0., 1.);
    x * x * (3. - 2. * x)
}

/// How far a class's path has gone from its first key to its second (0 to 1) `t` seconds into a look `length` seconds long whose hit is at
/// `hit` seconds (BC-11 to BC-15). None for Contact: its weight is the body's own lunge curve.
/// The most a path turns the eye about what it looks at (BC-19: the view never turns faster than 140 degrees a second, 45 in any half second).
pub const MAX_SWING: f32 = std::f32::consts::FRAC_PI_3;
/// The eye's way from the pose (`from_eye`, `from_look`) to the pose (`to_eye`, `to_look`) at `k` (0 to 1): the look slides straight, and the
/// eye goes round it, its angle about the look and its distance and height each eased from one pose to the other, so the eye never flies through
/// the thing it looks at (a straight line would, and turn the view over in a frame). The turn is the short way round and at most `MAX_SWING`;
/// when the two poses face opposite ways it goes the way `from_eye` stands from `aim`, and a turn near the point where that choice would flip fades out. Returns (eye, look).
pub fn swung(from_eye: [f32; 3], from_look: [f32; 3], to_eye: [f32; 3], to_look: [f32; 3], k: f32, aim: [f32; 3]) -> ([f32; 3], [f32; 3]) {
    let lerp = |p: [f32; 3], q: [f32; 3]| [p[0] + (q[0] - p[0]) * k, p[1] + (q[1] - p[1]) * k, p[2] + (q[2] - p[2]) * k];
    let sub = |p: [f32; 3], q: [f32; 3]| [p[0] - q[0], p[1] - q[1], p[2] - q[2]];
    let look = lerp(from_look, to_look);
    let (a, b) = (sub(from_eye, from_look), sub(to_eye, to_look));
    let (ra, rb) = ((a[0] * a[0] + a[2] * a[2]).sqrt(), (b[0] * b[0] + b[2] * b[2]).sqrt());
    if ra < 1e-3 || rb < 1e-3 {
        return (lerp(from_eye, to_eye), look);
    }
    let (ta, tb) = (a[0].atan2(a[2]), b[0].atan2(b[2]));
    let tau = std::f32::consts::TAU;
    // The turn is taken in a window of one whole circle, shifted a little towards the side the eye already stands on, so two poses facing
    // opposite ways always turn the same way; as the turn nears the window's edge (where it would jump the other way round) it fades to
    // nothing, so the eye's path has no jump in it.
    let (u, v) = (sub(from_eye, aim), sub(from_look, aim));
    let shift = 0.9 * if u[0] * v[2] - u[2] * v[0] >= 0. { 1. } else { -1. };
    let (lo, hi) = (shift - tau / 2., shift + tau / 2.);
    let turn = lo + (tb - ta - lo).rem_euclid(tau);
    let edge = ((turn - lo).min(hi - turn) / 0.6).clamp(0., 1.);
    let turn = turn * edge * edge * (3. - 2. * edge);
    let angle = ta + turn.clamp(-MAX_SWING, MAX_SWING) * k;
    let r = ra + (rb - ra) * k;
    let eye = [look[0] + r * angle.sin(), look[1] + a[1] + (b[1] - a[1]) * k, look[2] + r * angle.cos()];
    if eye.iter().all(|v| v.is_finite()) { (eye, look) } else { (lerp(from_eye, to_eye), look) }
}
pub fn weight(class: Class, t: f32, hit: f32, length: f32) -> Option<f32> {
    let p = if length > 0. { t / length } else { 1. };
    match class {
        Class::Contact => None,
        Class::Travel => Some(smoothstep(t / hit.max(0.05))),
        Class::Stream => Some(1.),
        Class::Target => Some(smoothstep(3. * p)),
        Class::SelfView => Some(smoothstep(p)),
        Class::Field => Some(smoothstep(p / 0.4)),
    }
}

/// How much faster the arc's clock runs beside a look of this class (BC-12, BC-15).
pub fn arc_rate(class: Option<Class>) -> f32 {
    match class {
        Some(Class::Stream) => 4.,
        Some(Class::Field) => 2.,
        _ => 1.,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(a: &[&str]) -> Vec<String> {
        a.iter().map(|s| s.to_string()).collect()
    }

    /// The reel's battle takes keep the wide view through an attack only when asked, and a pin is held to the arc's far end.
    #[test]
    fn the_reel_keeps_the_wide_view_and_a_pin_stops_at_the_far_end() {
        assert!(keeps_wide(&args(&["g", "--reel", "route1-beam", "--battle-keep-wide"])));
        assert!(!keeps_wide(&args(&["g", "--reel", "route1-beam", "--battle-arc-at", "36"])));
        assert_eq!(pinned_place(36., 24.), 24.);
        assert_eq!(pinned_place(10., 24.), 10.);
        assert_eq!(pinned_place(36., 0.), 0., "no arc: the pin stands at home");
    }

    /// BC-2: out and back with no turn over 3 degrees a second, 20 s each way for a full arc (a short one is not slower than 10 s),
    /// reaching the far end exactly and home again, for 60 simulated seconds at 60 frames a second.
    #[test]
    fn the_arc_turns_slowly_out_and_back() {
        for far in [ARC_FAR_SINGLE, 24., 12., ARC_FAR_DOUBLE, ARC_LEAST] {
            assert!(arc_degrees(0., far).abs() < 1e-4);
            assert!((arc_degrees(half_secs(far), far) - far).abs() < 1e-3, "{far}: the far end after half_secs");
            assert!(arc_degrees(2. * half_secs(far), far).abs() < 1e-3, "{far}: home again");
            let mut last = arc_degrees(0., far);
            let mut fastest = 0_f32;
            for f in 1..=3600 {
                let a = arc_degrees(f as f32 / 60., far);
                assert!((-1e-3..=far + 1e-3).contains(&a), "{far}: {a} outside the arc");
                fastest = fastest.max((a - last).abs() * 60.);
                last = a;
            }
            assert!(fastest <= ARC_MAX_SPEED, "{far}: turned {fastest} degrees a second");
        }
        assert!((half_secs(ARC_FAR_SINGLE) - 20.).abs() < 1e-4 && (half_secs(ARC_FAR_DOUBLE) - 10.).abs() < 1e-4);
    }

    /// BC-3 and BC-4: the far end is the last sample before the first that fails, nothing under 6 degrees; the table is raised to its
    /// neighbours and read in a straight line.
    #[test]
    fn the_far_end_stops_at_the_first_sample_that_fails() {
        assert_eq!(far_end(36., |_| true), 36.);
        assert_eq!(far_end(36., |d| d < 25.), 24.);
        assert_eq!(far_end(36., |d| d < 5.), 0., "under 6 degrees there is no arc");
        assert_eq!(far_end(36., |d| d < 30. && d != 10.), 8., "a failing sample ends it, though a later one passes");
        assert_eq!(raise_to_neighbours(&[1., 2., 1., 1., 3.]), vec![2., 2., 2., 3., 3.]);
        assert!((table_at(&[1., 2., 4.], 3.) - 3.).abs() < 1e-5 && table_at(&[1., 2., 4.], 99.) == 4.);
    }

    /// BC-7: hidden runs hold the arc at home unless they ask for it, and `--battle-arc-at` names a place.
    #[test]
    fn hidden_runs_hold_the_arc_at_home() {
        assert!(holds_at_home(&args(&["g", "--capture"])) && holds_at_home(&args(&["g", "--battle-flow-smoke"])) && holds_at_home(&args(&["g", "--battle-looks-pictures"])));
        assert!(!holds_at_home(&args(&["g"])) && !holds_at_home(&args(&["g", "--battle-flow-smoke", "--battle-arc-run"])));
        assert_eq!(pinned(&args(&["g", "--battle-arc-at", "24"])), Some(24.));
        assert_eq!(pinned(&args(&["g", "--battle-arc-at", "x"])), None);
    }

    /// BC-9: every recipe the rows have is named (an unknown one is None), and the classes go by the first rule that matches.
    #[test]
    fn every_recipe_has_a_camera_class() {
        let doc: serde_json::Value = serde_json::from_str(include_str!("../move-looks.json")).unwrap();
        let rows = doc["moves"].as_object().expect("move-looks.json moves");
        let mut seen = std::collections::BTreeSet::new();
        for (id, r) in rows {
            let recipe = r["recipe"].as_str().unwrap();
            seen.insert(recipe.to_string());
            assert!(class_of(recipe, r["body"].as_str().unwrap(), r["view"].as_str().unwrap(), false).is_some(), "{id}: recipe {recipe} has no class");
        }
        assert!(seen.len() >= 26, "{seen:?}");
        assert_eq!(class_of("weather", "lunge", "user", true), Some(Class::Field));
        assert_eq!(class_of("strike", "lunge", "both", true), Some(Class::SelfView));
        assert_eq!(class_of("strike", "lunge", "both", false), Some(Class::Contact));
        assert_eq!(class_of("beam", "spot", "both", false), Some(Class::Stream));
        assert_eq!(class_of("projectile", "spot", "both", false), Some(Class::Travel));
        assert_eq!(class_of("aura", "spot", "both", false), Some(Class::Target));
        assert_eq!(class_of("nonsense", "spot", "both", false), None);
        assert!(arc_rate(Some(Class::Stream)) * 2.83 <= 11.4 && arc_rate(Some(Class::Field)) == 2. && arc_rate(None) == 1., "a beam's arc runs four times as fast: 11 degrees a second at most");
    }

    /// BC-11 to BC-15: the path weights start at 0 and end at 1 where the rules say.
    #[test]
    fn the_path_weights_go_from_the_first_key_to_the_second() {
        for class in [Class::Travel, Class::Target, Class::SelfView, Class::Field] {
            assert_eq!(weight(class, 0., 1., 3.), Some(0.), "{class:?}");
            assert_eq!(weight(class, 3., 1., 3.), Some(1.), "{class:?}");
        }
        assert_eq!(weight(Class::Contact, 1., 1., 3.), None);
        assert_eq!(weight(Class::Stream, 0., 1., 3.), Some(1.));
        assert_eq!(weight(Class::Travel, 1., 1., 3.), Some(1.), "a shot has arrived at its hit");
        assert!(weight(Class::Target, 0.5, 1., 3.).unwrap() > 0.4, "the lean is done by a third of the look");
    }
}

// Design 2.0.0 section 11, B: between moves and while the game waits the wide view answers the battle. It leans toward the one who acts
// and back, and comes closer for a faint or a catch, inside the arc that was tested (nothing new can be covered) and no faster than the arc
// itself goes. A move's own camera is another matter (the move's file says it): no cue is given while one plays.

/// What the battle does that the wide view answers.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Cue {
    Acts { foe: bool },
    Falls,
    Caught,
    /// A move's hit lands: `foe` is the one hit.
    Hit { foe: bool },
    /// A Pokemon goes back into its ball or comes out of one.
    Switch { foe: bool },
    /// The command menu opens: the view is the arc's own again.
    Menu,
}
/// Degrees of lean: further along the arc (more side-on) for the foe, back toward home for the player's side.
pub const LEAN: f32 = 4.;
/// The share of the distance taken off for a faint or a catch.
pub const CLOSER: f32 = 0.06;
/// A cue is held this long before the view eases back.
pub const CUE_SECS: f32 = 1.5;

#[derive(Default)]
pub struct Answer {
    lean: f32,
    near: f32,
    held: f32,
    closer: f32,
    shown: Option<f32>,
}

/// The fastest the arc of this length turns (the middle of its swing), degrees a second.
pub fn peak_rate(far: f32) -> f32 {
    PI * far / (2. * half_secs(far))
}

impl Answer {
    /// Whether a faint or a catch holds the view closer, or is still easing back from it: Let's Go's waiting clip yields to that.
    pub fn closer_on(&self) -> bool {
        self.near > 0. || self.closer > 0.
    }

    pub fn cue(&mut self, cue: Cue) {
        (self.lean, self.near) = match cue {
            Cue::Acts { foe } | Cue::Hit { foe } | Cue::Switch { foe } => (if foe { LEAN } else { -LEAN }, 0.),
            Cue::Falls | Cue::Caught => (self.lean, CLOSER),
            Cue::Menu => (0., 0.),
        };
        self.held = CUE_SECS;
    }

    /// One frame: the arc's own angle and far end in; the angle shown and the share of the table's distance out. `fits`: whether the view
    /// still holds every battler at that share.
    pub fn frame(&mut self, dt: f32, arc: f32, far: f32, fits: impl Fn(f32) -> bool) -> (f32, f32) {
        self.held = (self.held - dt).max(0.);
        if self.held == 0. {
            (self.lean, self.near) = (0., 0.);
        }
        let goal = (arc + self.lean).clamp(0., far);
        let was = self.shown.unwrap_or(arc).min(far);
        let step = peak_rate(far) * dt;
        let shown = was + (goal - was).clamp(-step, step);
        self.shown = Some(shown);
        // (six per cent of a few metres in a second: under the eye's own limit)
        let next = self.closer + (self.near - self.closer).clamp(-CLOSER * dt, CLOSER * dt);
        if next <= self.closer || fits(1. - next) {
            self.closer = next;
        }
        (shown, 1. - self.closer)
    }
}

#[cfg(test)]
mod answer_tests {
    use super::*;

    const DT: f32 = 0.05;
    /// `secs` of frames with the arc standing at `arc` of `far`; the last frame's answer, and every step no faster than the arc's own.
    fn run(a: &mut Answer, secs: f32, arc: f32, far: f32) -> (f32, f32) {
        let mut last = a.frame(0., arc, far, |_| true);
        for _ in 0..(secs / DT) as usize {
            let now = a.frame(DT, arc, far, |_| true);
            assert!((now.0 - last.0).abs() <= peak_rate(far) * DT + 1e-4, "{} then {}", last.0, now.0);
            assert!(now.0 >= 0. && now.0 <= far, "{} outside the tested arc", now.0);
            last = now;
        }
        last
    }

    #[test]
    fn with_no_cue_the_view_is_the_arc_s_own() {
        let mut a = Answer::default();
        assert_eq!(run(&mut a, 1., 7., 14.), (7., 1.));
    }

    #[test]
    fn a_move_leans_toward_the_one_who_acts_and_back() {
        for (foe, want) in [(true, 11.), (false, 3.)] {
            let mut a = Answer::default();
            run(&mut a, 0.2, 7., 14.);
            a.cue(Cue::Acts { foe });
            let led = run(&mut a, CUE_SECS - 0.1, 7., 14.).0;
            assert!((led - 7.) * (want - 7.) > 0., "toward {want}: {led}");
            assert!((run(&mut a, 6., 7., 14.).0 - 7.).abs() < 1e-3, "and back");
        }
    }

    #[test]
    fn a_hit_leans_toward_the_one_hit_and_the_menu_lets_go() {
        for (foe, want) in [(true, 11.), (false, 3.)] {
            let mut a = Answer::default();
            run(&mut a, 0.2, 7., 14.);
            a.cue(Cue::Hit { foe });
            let led = run(&mut a, CUE_SECS - 0.5, 7., 14.).0;
            assert!((led - 7.) * (want - 7.) > 0., "toward {want}: {led}");
            a.cue(Cue::Menu);
            assert!((run(&mut a, 3., 7., 14.).0 - 7.).abs() < 1e-3, "and the menu lets go");
        }
    }

    #[test]
    fn the_lean_never_leaves_the_tested_arc() {
        let mut a = Answer::default();
        a.cue(Cue::Acts { foe: true });
        run(&mut a, 1., 13., 14.);
        a.cue(Cue::Acts { foe: false });
        run(&mut a, 1., 1., 14.);
        let mut none = Answer::default();
        none.cue(Cue::Acts { foe: true });
        assert_eq!(run(&mut none, 1., 0., 0.).0, 0., "no arc, no turn");
    }

    #[test]
    fn a_faint_or_a_catch_comes_closer_and_back() {
        for cue in [Cue::Falls, Cue::Caught] {
            let mut a = Answer::default();
            a.cue(cue);
            let near = run(&mut a, 1.2, 0., 0.).1;
            assert!(near < 0.95 && near >= 1. - CLOSER - 1e-4, "{near}");
            assert!((run(&mut a, 3., 0., 0.).1 - 1.).abs() < 1e-3);
        }
    }

    #[test]
    fn it_comes_only_as_close_as_every_battler_still_fits() {
        let mut a = Answer::default();
        a.cue(Cue::Falls);
        let mut share = 1.;
        // (within the cue's hold, CUE_SECS: after it the view eases back out)
        for _ in 0..25 {
            share = a.frame(DT, 0., 0., |k| k >= 0.98).1;
        }
        assert!(share >= 0.98 && share < 0.985, "{share}");
    }
}

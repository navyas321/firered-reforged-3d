//! 0.26.0 step O3 (design MOVES-animation-overhaul.md MO-8, MO-17): how the TARGET answers a hit, and how big the hit shows.
//!
//! Seven answers, chosen per move from FireRed's own tasks on the target (tools/gen_move_o3.py writes the word in each row's `reaction`):
//! pushed back, lifted and dropped, spun, pressed flat, shaken in place, held stiff, pulled toward the user. Each is a pose of the target's model
//! over a short window after the hit; at the window's two ends it is exactly at rest. Three sizes (MO-17) by the part of its HP the target lost:
//! under a quarter, under a half, more; the size changes the answer and the burst at the hit, and nothing is shown that the engine's own number
//! did not say. Pure: no engine, so every answer and size is a unit test.
use crate::move_tasks::Pose;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Answer {
    Pushed,
    Lifted,
    Spun,
    Pressed,
    Shaken,
    Stiff,
    Pulled,
}

impl Answer {
    pub const ALL: [Answer; 7] = [Answer::Pushed, Answer::Lifted, Answer::Spun, Answer::Pressed, Answer::Shaken, Answer::Stiff, Answer::Pulled];
    /// The row's word; a row with none (a move that does no damage has no push, a model-less row) answers as it always did: pushed.
    pub fn named(word: &str) -> Answer {
        match word {
            "lifted" => Answer::Lifted,
            "spun" => Answer::Spun,
            "pressed" => Answer::Pressed,
            "shaken" => Answer::Shaken,
            "stiff" => Answer::Stiff,
            "pulled" => Answer::Pulled,
            _ => Answer::Pushed,
        }
    }
    pub fn word(self) -> &'static str {
        match self {
            Answer::Pushed => "pushed",
            Answer::Lifted => "lifted",
            Answer::Spun => "spun",
            Answer::Pressed => "pressed",
            Answer::Shaken => "shaken",
            Answer::Stiff => "stiff",
            Answer::Pulled => "pulled",
        }
    }
    /// How much of the look's length the answer takes after the hit.
    pub fn window(self) -> f32 {
        match self {
            Answer::Pushed => 0.25,
            Answer::Spun => 0.35,
            _ => 0.3,
        }
    }
}

/// The size of a hit (MO-17): 0 for under a quarter of the target's HP lost, 1 for under a half, 2 for more. No HP to lose is a middle hit.
pub fn damage_size(lost: u32, max: u32) -> u8 {
    if max == 0 {
        1
    } else if lost * 4 < max {
        0
    } else if lost * 2 < max {
        1
    } else {
        2
    }
}

/// How far the answer goes for a size (the middle size is the answer as it is).
pub fn size_k(size: u8) -> f32 {
    [0.75, 1.0, 1.4][usize::from(size.min(2))]
}

/// How big the burst at the hit is for a size (what lands on the target is this much larger or smaller).
pub fn burst_k(size: u8) -> f32 {
    [0.8, 1.0, 1.25][usize::from(size.min(2))]
}

fn smooth(x: f32) -> f32 {
    let x = x.clamp(0., 1.);
    x * x * (3. - 2. * x)
}

/// Quick in, held, slow out: 0 at both ends of the window.
fn envelope(x: f32) -> f32 {
    if x < 0.2 {
        smooth(x / 0.2)
    } else if x < 0.6 {
        1.
    } else {
        1. - smooth((x - 0.6) / 0.4)
    }
}

/// Where in its window the answer is at `u` of the look when the hit is at `h`: None before the hit and after the window. The window is cut
/// short so that it always ends by the look's end (a Pokemon never keeps an answer's pose past its look).
pub fn progress(answer: Answer, u: f32, h: f32) -> Option<f32> {
    if u >= 1. {
        return None;
    }
    let window = answer.window().min((1. - h).max(0.05));
    let x = (u - h) / window;
    (0. ..1.).contains(&x).then_some(x)
}

/// The target's pose `x` (0 to 1) through its window, `away` the unit way from the user to the target on the ground, `height` its own height
/// in metres, `reach` how far a push goes (the row's push, metres). Offsets are along the world's axes; the yaw, roll and scale are the model's.
pub fn pose(answer: Answer, size: u8, away: [f32; 3], height: f32, reach: f32, x: f32) -> Pose {
    if !(0. ..1.).contains(&x) {
        return Pose::REST;
    }
    let k = size_k(size);
    let sideways = [-away[2], 0., away[0]];
    let mut p = Pose::REST;
    match answer {
        Answer::Pushed => {
            let f = (1. - x).powi(2) * (x * 8.).min(1.) * reach * k;
            p.offset = [away[0] * f, 0., away[2] * f];
        }
        Answer::Lifted => {
            let rise = (0.35 * height * k).min(0.6) * (std::f32::consts::PI * x).sin();
            p.offset[1] = rise;
            p.roll = 0.1 * k * (std::f32::consts::TAU * x).sin();
        }
        Answer::Spun => {
            let turns = if size >= 2 { 2. } else { 1. };
            p.yaw = std::f32::consts::TAU * turns * smooth(x);
            p.offset[1] = 0.06 * height * k * (std::f32::consts::PI * x).sin();
        }
        Answer::Pressed => {
            let e = envelope(x);
            let flat = 1. - 0.28 * k * e;
            let wide = 1. + 0.12 * k * e;
            p.scale = [wide, flat, wide];
        }
        Answer::Shaken => {
            let f = (std::f32::consts::TAU * 3.5 * x).sin() * (1. - x) * (0.14 * height * k).min(0.3);
            p.offset = [sideways[0] * f, 0., sideways[2] * f];
        }
        Answer::Stiff => {
            let e = envelope(x);
            p.roll = -0.12 * k * e;
            let tremor = (std::f32::consts::TAU * 14. * x).sin() * 0.01 * height * k * e;
            p.offset = [sideways[0] * tremor, 0., sideways[2] * tremor];
        }
        Answer::Pulled => {
            let f = -(std::f32::consts::PI * x).sin() * reach * k;
            p.offset = [away[0] * f, 0., away[2] * f];
        }
    }
    p
}

#[cfg(test)]
mod tests {
    use super::*;

    const AWAY: [f32; 3] = [0., 0., -1.];

    #[test]
    fn every_answer_rests_at_both_ends_and_moves_in_between() {
        for a in Answer::ALL {
            for size in 0..3 {
                assert_eq!(pose(a, size, AWAY, 1., 0.2, -0.01), Pose::REST, "{a:?}");
                assert_eq!(pose(a, size, AWAY, 1., 0.2, 1.0), Pose::REST, "{a:?}");
                assert_eq!(pose(a, size, AWAY, 1., 0.2, 0.0), Pose::REST, "{a:?} starts at rest");
                let moved = (1..20).any(|i| pose(a, size, AWAY, 1., 0.2, i as f32 / 20.) != Pose::REST);
                assert!(moved, "{a:?} moves");
            }
        }
    }

    #[test]
    fn the_words_round_trip_and_an_unknown_word_pushes() {
        for a in Answer::ALL {
            assert_eq!(Answer::named(a.word()), a);
        }
        assert_eq!(Answer::named(""), Answer::Pushed);
        assert_eq!(Answer::named("nonsense"), Answer::Pushed);
    }

    #[test]
    fn the_sizes_split_at_a_quarter_and_a_half_of_the_hp_lost() {
        assert_eq!([damage_size(0, 100), damage_size(24, 100), damage_size(25, 100), damage_size(49, 100), damage_size(50, 100), damage_size(100, 100)], [0, 0, 1, 1, 2, 2]);
        assert_eq!(damage_size(5, 0), 1);
        assert!(size_k(0) < size_k(1) && size_k(1) < size_k(2));
        assert!(burst_k(0) < burst_k(1) && burst_k(1) < burst_k(2));
    }

    #[test]
    fn a_bigger_hit_goes_further() {
        let reach = |a, s| pose(a, s, AWAY, 1., 0.2, 0.3).offset.iter().map(|v| v * v).sum::<f32>().sqrt();
        for a in [Answer::Pushed, Answer::Pulled, Answer::Lifted, Answer::Shaken] {
            assert!(reach(a, 0) < reach(a, 1) && reach(a, 1) < reach(a, 2), "{a:?}");
        }
        assert!(pose(Answer::Pressed, 2, AWAY, 1., 0., 0.4).scale[1] < pose(Answer::Pressed, 0, AWAY, 1., 0., 0.4).scale[1]);
        assert!(pose(Answer::Spun, 2, AWAY, 1., 0., 0.9).yaw > pose(Answer::Spun, 1, AWAY, 1., 0., 0.9).yaw);
    }

    #[test]
    fn a_push_goes_away_from_the_user_and_a_pull_toward_it() {
        assert!(pose(Answer::Pushed, 1, AWAY, 1., 0.2, 0.2).offset[2] < 0.);
        assert!(pose(Answer::Pulled, 1, AWAY, 1., 0.2, 0.5).offset[2] > 0.);
    }

    #[test]
    fn the_window_ends_by_the_look_s_end() {
        for a in Answer::ALL {
            for h in [0.1, 0.5, 0.8, 0.95] {
                assert!(progress(a, h - 0.01, h).is_none(), "{a:?}: not before the hit");
                assert!(progress(a, h + 0.001, h).is_some(), "{a:?}: starts at the hit");
                assert!(progress(a, 1.0, h).is_none(), "{a:?} h {h}: over by the look's end");
            }
        }
    }
}

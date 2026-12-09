//! 0.18.0 part A, shiny Pokemon: the sparkle FireRed plays when a shiny Pokemon comes out (SH-4) and the twinkle a shiny wild
//! Pokemon shows in the grass (SH-5), as pure numbers (no renderer): where each star is and how big at any moment, so the stage
//! draws a frame without keeping any state, and a test can read the schedule against FireRed's own lines.
//!
//! FireRed (src/battle_anim_special.c 2040-2200, TryShinyAnimation / AnimTask_ShinySparkles): two tasks start together when a
//! shiny battler's sprite is visible. Each waits 60 frames (and until the ball's particles are gone), then every 4th frame makes
//! one of five stars at the battler's centre (the first a wish star, the other four mini twinkling stars). Task 1's stars circle
//! the Pokemon (Sin / Cos of an angle that grows 12 of 256 a frame, radius 24 px, gone when it passes 255); task 2's stars start at
//! (-32, +32) from the centre, hidden for 4 frames, then move +5 right and 5 up a frame until x passes 32. SE_SHINY plays once, with
//! task 2's first star. A battler's sprite is 64 px high, so a pixel here is 1/64 of the Pokemon's drawn height.

/// Frames a second FireRed counts (the GBA's 60).
pub const FPS: f32 = 60.;
/// AnimTask_ShinySparkles waits this many frames before its first star (data[13] < 60).
pub const WAIT_FRAMES: f32 = 60.;
/// Stars each task makes (data[11] stops at 5).
pub const STARS: usize = 5;
/// A star is made every 4th frame (`counter & 3`).
pub const SPAWN_EVERY: f32 = 4.;
/// A battler's sprite side in pixels: the unit the effect's pixel numbers are given in.
pub const SPRITE_PX: f32 = 64.;
/// Task 1's circle: radius in pixels, the angle's step a frame, and the full turn (Sin and Cos take 0 to 255).
pub const RING_RADIUS_PX: f32 = 24.;
pub const RING_STEP: f32 = 12.;
pub const RING_TURN: f32 = 256.;
/// Task 2's line: where it starts (x right, y down from the centre, in pixels), the step a frame, the hidden frames and the x it ends past.
pub const RISE_START_PX: [f32; 2] = [-32., 32.];
pub const RISE_STEP_PX: [f32; 2] = [5., -5.];
pub const RISE_HIDDEN_FRAMES: f32 = 4.;
pub const RISE_END_X_PX: f32 = 32.;

/// Which of the two tasks a star belongs to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Task {
    /// The ring circling the Pokemon.
    Ring,
    /// The line rising from its lower left to its upper right.
    Rise,
}

/// One star at a moment: its place from the Pokemon's centre in the Pokemon's own heights (x to the right of the screen, y up),
/// its size and its opacity (0 to 1).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Star {
    pub task: Task,
    /// 0 to 4: the order it was made in; star 0 is the wish star, the larger one.
    pub index: usize,
    pub offset: [f32; 2],
    pub size: f32,
    pub alpha: f32,
}

/// The last frame (after the wait) a star of the ring is still drawn: made at frame 16, it lives while its angle is within 255.
pub fn ring_life_frames() -> f32 {
    (RING_TURN / RING_STEP).floor() + 1.
}
/// How many frames the rise's star is drawn: 4 hidden, then until x has passed 32 from -32 in steps of 5.
pub fn rise_visible_frames() -> f32 {
    ((RISE_END_X_PX - RISE_START_PX[0]) / RISE_STEP_PX[0]).floor()
}
/// Frames from the end of the wait until the last star has gone (the last star is made at 4 * 4 frames).
pub fn effect_frames() -> f32 {
    let last = SPAWN_EVERY * (STARS - 1) as f32;
    (last + ring_life_frames()).max(last + RISE_HIDDEN_FRAMES + rise_visible_frames())
}
/// Seconds of the whole effect, wait included, from the frame the Pokemon's sprite is visible (a battle waits this long).
pub fn total_secs() -> f32 {
    (WAIT_FRAMES + effect_frames()) / FPS
}

/// The wish star's size and a mini star's, in the Pokemon's heights (the art is 16 px and 8 px of the 64-px sprite).
const WISH_SIZE: f32 = 16. / SPRITE_PX;
const MINI_SIZE: f32 = 10. / SPRITE_PX;

/// The stars shown `frame` frames after the wait ended (before it: none), the ring's first then the line's.
pub fn stars_at(frame: f32) -> Vec<Star> {
    let mut out = Vec::new();
    if frame < 0. {
        return out;
    }
    for task in [Task::Ring, Task::Rise] {
        for index in 0..STARS {
            let age = frame - SPAWN_EVERY * index as f32;
            if age < 0. {
                continue;
            }
            let size = if index == 0 { WISH_SIZE } else { MINI_SIZE };
            match task {
                Task::Ring => {
                    let angle = age.floor() * RING_STEP;
                    if angle > RING_TURN - 1. {
                        continue;
                    }
                    let turn = angle * std::f32::consts::TAU / RING_TURN;
                    // x2 = Sin(angle, 24), y2 = Cos(angle, 24), y down on the GBA: up is the other way.
                    let (x, y) = (RING_RADIUS_PX * turn.sin(), -RING_RADIUS_PX * turn.cos());
                    out.push(Star { task, index, offset: [x / SPRITE_PX, y / SPRITE_PX], size, alpha: twinkle(age) });
                }
                Task::Rise => {
                    let steps = age.floor() - RISE_HIDDEN_FRAMES;
                    if steps < 1. {
                        continue;
                    }
                    let (x, y) = (RISE_START_PX[0] + RISE_STEP_PX[0] * steps, RISE_START_PX[1] + RISE_STEP_PX[1] * steps);
                    if x > RISE_END_X_PX {
                        continue;
                    }
                    out.push(Star { task, index, offset: [x / SPRITE_PX, -y / SPRITE_PX], size, alpha: twinkle(age) });
                }
            }
        }
    }
    out
}

/// A star flickers between bright and a little dimmer as it goes (the mini twinkling stars' look).
fn twinkle(age: f32) -> f32 {
    0.8 + 0.2 * (age * 1.7).sin()
}

/// SH-5: how long a shiny wild Pokemon's twinkle in the field lasts, and how often it comes, in seconds.
pub const FIELD_TWINKLE_SECS: f32 = 0.7;
pub const FIELD_TWINKLE_EVERY: f32 = 3.5;

/// The twinkle over a shiny wild Pokemon's head at time `t` seconds: how far through it is, 0 to 1, or None between twinkles.
/// `phase` (the Pokemon's own number) puts two shiny Pokemon's twinkles at different moments.
pub fn field_twinkle(t: f32, phase: u32) -> Option<f32> {
    let offset = (phase % 997) as f32 / 997. * FIELD_TWINKLE_EVERY;
    let at = (t + offset).rem_euclid(FIELD_TWINKLE_EVERY);
    (at < FIELD_TWINKLE_SECS).then(|| at / FIELD_TWINKLE_SECS)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// FireRed's own numbers (battle_anim_special.c 2166-2200): the ring's star is at the bottom (y2 = Cos(0, 24) = +24 down) when made,
    /// a quarter turn on after 5.33 frames, and gone once its angle passes 255 (22 frames: 21 * 12 = 252); the line's star starts at
    /// (-32, +32), shows from the 5th frame, moves 5 and 5 a frame and is gone once x passes 32.
    #[test]
    fn the_schedule_is_fire_reds() {
        let r = RING_RADIUS_PX / SPRITE_PX;
        let first = stars_at(0.);
        // At frame 0 only the first star of each task exists: the ring's at the bottom, the line's still hidden.
        assert_eq!(first.len(), 1);
        assert!((first[0].offset[0]).abs() < 1e-6 && (first[0].offset[1] + r).abs() < 1e-6, "{first:?}");
        // The ring's first star after 8 frames: angle 96 of 256, a bit past a quarter turn (right of the centre, above it).
        let ring0 = stars_at(8.).into_iter().find(|s| s.task == Task::Ring && s.index == 0).unwrap();
        assert!(ring0.offset[0] > 0. && ring0.offset[1] > -r, "{ring0:?}");
        // The line's first star at frame 5 (one step after its 4 hidden frames): (-27, +27 down) px.
        let rise0 = stars_at(5.).into_iter().find(|s| s.task == Task::Rise && s.index == 0).unwrap();
        assert!((rise0.offset[0] * SPRITE_PX + 27.).abs() < 1e-4 && (rise0.offset[1] * SPRITE_PX + 27.).abs() < 1e-4, "{rise0:?}");
        // It is gone once x has passed 32: 13 steps, so after frame 4 + 12.
        assert!(stars_at(16.).iter().any(|s| s.task == Task::Rise && s.index == 0));
        assert!(!stars_at(17.).iter().any(|s| s.task == Task::Rise && s.index == 0));
        // The ring's first star lives 22 frames (angle 252 at the last), the last star is made at frame 16.
        assert!(stars_at(21.).iter().any(|s| s.task == Task::Ring && s.index == 0));
        assert!(!stars_at(22.).iter().any(|s| s.task == Task::Ring && s.index == 0));
        assert!(stars_at(16.).iter().any(|s| s.task == Task::Ring && s.index == 4));
        // Nothing is left after the effect's length, and the whole thing is the 60-frame wait plus it.
        assert!(stars_at(effect_frames()).is_empty());
        assert_eq!(effect_frames(), 38.);
        assert!((total_secs() * FPS - 98.).abs() < 1e-3);
    }

    /// SH-1 (pokemon.c 6062, constants/pokemon.h 185): a shiny value under 8 of 65,536 is shiny; Modern's 16 takes the next eight too. The
    /// rules' preset says which. SH-2: an OT_ID_RANDOM_NO_SHINY Pokemon never passes either, and a Pokemon made for a battle (a trainer's)
    /// is never shiny; a wild one's ids are the player's.
    #[test]
    pub(crate) fn the_shiny_test_is_fire_reds_and_the_rules_choose_the_odds() {
        use crate::core::{self, OtId, Rules, is_shiny_under};
        let ot = 0x1234_5678u32;
        // A personality whose halves, exclusive-or'd with the trainer id's, make exactly `value`.
        let with = |value: u32| ((ot >> 16) ^ (ot & 0xFFFF) ^ value) << 16;
        assert!(is_shiny_under(ot, with(7), core::SHINY_ODDS) && !is_shiny_under(ot, with(8), core::SHINY_ODDS));
        assert!(is_shiny_under(ot, with(15), core::SHINY_ODDS_MODERN) && !is_shiny_under(ot, with(16), core::SHINY_ODDS_MODERN));
        assert_eq!((Rules::firered().shiny_odds(), Rules::modern().shiny_odds()), (8, 16));
        let data = core::Data::source();
        let mut rng = core::Rng { state: 7, calls: 0 };
        for _ in 0..300 {
            let m = core::Pokemon::create(&data, &mut rng, 16, 5, 32, None, OtId::RandomNoShiny, ot).unwrap();
            assert!(!is_shiny_under(m.ot_id, m.personality, core::SHINY_ODDS_MODERN));
        }
        let wild = core::Pokemon::create(&data, &mut rng, 16, 5, 32, Some(with(3)), OtId::Player, ot).unwrap();
        assert!(is_shiny_under(wild.ot_id, wild.personality, core::SHINY_ODDS));
        // A battler made for a battle with personality 0 (the value would be 0) is not shiny.
        let bd = crate::battle::Data::source();
        let trainers = crate::battle::Mon::create_at_level(&bd, 0, 5, [31; 6], [0; 6], 0).unwrap();
        assert!(!is_shiny_under(trainers.ot_id, trainers.personality, core::SHINY_ODDS_MODERN));
    }

    /// SH-3: a shiny battler wears its kind's shiny model (the key with the suffix) and a Mega Evolved one its form's; one that is not
    /// shiny, and not Mega, wears nothing beyond its kind's.
    #[test]
    fn a_shiny_battler_wears_the_shiny_key() {
        let bd = crate::battle::Data::source();
        let mut m = crate::battle::Mon::create_at_level(&bd, 0, 5, [31; 6], [0; 6], 0).unwrap();
        let kind = m.kind_key();
        assert_eq!(m.form_key(), None);
        (m.ot_id, m.personality) = (0, 0);
        assert_eq!(m.form_key(), Some(format!("{kind}_shiny")));
        m.mega = Some("charizard_mega_x".into());
        assert_eq!(m.form_key().as_deref(), Some("charizard_mega_x_shiny"));
    }

    /// Nothing before the wait is over, and the twinkle in the field comes and goes.
    #[test]
    fn nothing_before_the_wait_and_the_field_twinkle_comes_and_goes() {
        assert!(stars_at(-1.).is_empty());
        let shown = (0..400).filter(|i| field_twinkle(*i as f32 * 0.05, 7).is_some()).count();
        assert!(shown > 0 && shown < 100, "{shown} of 400 samples");
        assert!(field_twinkle(0.3, 0).is_some_and(|k| (0. ..=1.).contains(&k)));
    }
}

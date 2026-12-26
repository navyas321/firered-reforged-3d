//! The Pokemon Center's healing as a scene (BL-3194): the pure rules, shared by every Center.
//!
//! FireRed's own effect (src/field_effect.c, FldEff_PokecenterHeal and the PokeballGlowEffect_* steps, in sixtieths of
//! a second): a ball is put on the machine at frame 0 and one more every 25 frames (SE_BALL with each), 32 frames
//! after the last one the heal jingle starts and the balls and the monitor flash: three waves of four steps of 8
//! frames (the monitor's own animation is three loops of 32), then a last flash of 24 frames that ends at full
//! glow, 30 frames held, and the balls go. The effect ends when the jingle has. The timings here are those numbers;
//! the jingle's own length and the sounds are the sound player's (sound.rs `heal_effect`), whose clock the scene
//! follows.
//!
//! Where the balls stand is a rule, not a list of rooms: the machine is the plan's piece of kind "healing machine"
//! (rooms.rs, by the metatile FireRed's map has for it) and the balls take six places on its top, two rows of three.
use crate::floor_geom::{Rect, Side};
use crate::{Cell, Map};

/// Frames between one ball put down and the next (PokeballGlowEffect_PlaceBalls: sTimer = 25).
pub const BALL_EVERY: u64 = 25;
/// Frames from the last ball to the jingle (PokeballGlowEffect_TryPlaySe: sTimer = 32).
pub const SETTLE: u64 = 32;
/// The glow steps by one level every 8 frames and a wave is four of them (sTimer = 8, sCounter & 3).
pub const STEP: u64 = 8;
pub const WAVE: u64 = 4 * STEP;
/// Waves of the first flash (FlashFirstThree: until sNumFlashed >= 3), the monitor's loops likewise (sAnim_Flicker, LOOP(3)).
pub const WAVES: u64 = 3;
/// The last flash (FlashLast: until sCounter == 3) and the wait that ends the effect (WaitAfterFlash: sTimer = 30).
pub const LAST_FLASH: u64 = 3 * STEP;
pub const HELD: u64 = 30;
/// The machine takes the team's six.
pub const PLACES: usize = 6;
/// How far apart the centres of two neighbouring balls stand on the machine, in metres: a true-size ball (8.5 cm across, the one size
/// a ball is in the game) and a hand's width of cup around it. The Let's Go machine model of a Center (one mesh, 2.1 by 0.95 m, with
/// no named cup or tray node) gives no cup places to read, so this one number places them, from the machine's centre, in two rows
/// of three; it is kept inside the machine's own rectangle (the `min`s in `places`) for a machine drawn smaller.
pub const CUP_PITCH: f32 = 0.14;
/// The glow of a step of a wave: sPokeballGlowReds {16, 12, 8, 0}, a glow of (16 - level) / 16.
const GLOW: [f32; 4] = [0., 0.25, 0.5, 1.];
/// The step each ball starts its wave at: FireRed's palette entries lag one another by one step (sCounter + 3, + 2, + 1, + 0).
const LAG: [u64; PLACES] = [3, 2, 1, 0, 3, 2];
/// The monitor's picture for each of sAnim_Flicker's frames (frame, length): 1, 2, 3, 2, 1, 0.
const MONITOR: [(usize, u64); 6] = [(1, 5), (2, 5), (3, 7), (2, 5), (1, 5), (0, 5)];
/// How bright each picture of the monitor is (0 dark, 3 full).
const MONITOR_GLOW: [f32; 4] = [0., 0.4, 0.75, 1.];

/// A card of Let's Go's screen rises to its place over these frames (pc_poke01 to 06: five frames at 30 a second).
pub const CARD_RISE: u64 = 10;
/// The cards' own clip (pc_poke_s: 60 frames at 30 a second) holds them at their places, whole, until its frame 54, then draws them
/// toward the middle, small and faded, by its frame 59: these, at 60 a second from the jingle.
pub const CARD_HOLD: u64 = 108;
pub const CARD_GO: u64 = 10;
/// What each card's clip (pc_poke_s) moves it by from its place to its last key (where its size is 0): across, up.
const CARD_MOVES: [[f32; 2]; 6] = [[74.2, -38.8], [-1.4, -38.8], [-78.4, -38.8], [75.1, 19.5], [-1.5, 19.8], [-79.9, 19.5]];
/// The clip's own places: from its first column to its third, and from its lower row to its upper.
const CLIP_SPREAD: [f32; 2] = [187.6, 86.1];

/// How much larger a card stands `since` frames after the jingle: 1.07 and back every third of a second while it waits (the clip's
/// keys to its frame 40).
pub fn card_bounce(since: u64) -> f32 {
    if since >= 80 {
        return 1.;
    }
    let at = (since % 20) as f32;
    1. + 0.07 * if at <= 10. { at / 10. } else { (20. - at) / 10. }
}

/// A card's alpha as it goes `together` (0 to 1): the clip's `OnGameAlpha`, a smooth step.
pub fn card_alpha(together: f32) -> f32 {
    1. - together * together * (3. - 2. * together)
}

/// What the effect does at each frame for a team of `mons` (1 to 6; a team of none is a team of one: FireRed's
/// script plays the effect anyway).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Timeline {
    pub mons: usize,
}

impl Timeline {
    pub fn new(mons: usize) -> Self {
        Self { mons: mons.clamp(1, PLACES) }
    }
    /// The frame ball `k` (from 0) is put on the machine.
    pub fn placed_at(&self, k: usize) -> u64 {
        BALL_EVERY * k as u64
    }
    /// How many balls stand on the machine at `frame`: as Let's Go's, they stay in their cups until the effect ends.
    pub fn balls(&self, frame: u64) -> usize {
        (0..self.mons).filter(|k| frame >= self.placed_at(*k)).count()
    }
    /// The frame the jingle starts and the light with it.
    pub fn light_from(&self) -> u64 {
        self.placed_at(self.mons - 1) + SETTLE
    }
    /// The frame the balls go (and the glow leaves with them).
    pub fn balls_go(&self) -> u64 {
        self.light_from() + WAVES * WAVE + LAST_FLASH + HELD
    }
    /// How much ball `k` glows at `frame`, 0 to 1: a wave of four steps repeated three times, each ball a step behind
    /// the one before it; then the last flash, all together, rising to the half and then the full glow, held.
    pub fn glow(&self, frame: u64, k: usize) -> f32 {
        let Some(t) = frame.checked_sub(self.light_from()) else { return 0. };
        if frame >= self.balls_go() {
            return 0.;
        }
        if t < WAVES * WAVE {
            let at = t + LAG[k.min(PLACES - 1)] * STEP;
            let (step, into) = (((at / STEP) % 4) as usize, (at % STEP) as f32 / STEP as f32);
            // Each level eases to the next; the full glow falls away over the last step to the dark.
            return if step < 3 { GLOW[step] + (GLOW[step + 1] - GLOW[step]) * into } else { GLOW[3] * (1. - into) };
        }
        let t = t - WAVES * WAVE;
        if t < LAST_FLASH {
            let (step, into) = ((t / STEP) as usize, (t % STEP) as f32 / STEP as f32);
            return GLOW[step] + (GLOW[step + 1] - GLOW[step]) * into;
        }
        1.
    }
    /// Where card `k` of the screen is at `frame`: (how far it has risen to its place, how far it has drawn to the middle and faded), both
    /// 0 to 1; None while it is not shown.
    pub fn card(&self, frame: u64, k: usize) -> Option<(f32, f32)> {
        if k >= self.mons || frame < self.placed_at(k) || frame >= self.balls_go() {
            return None;
        }
        let together = frame.checked_sub(self.light_from() + CARD_HOLD).map_or(0., |t| t as f32 / CARD_GO as f32);
        (together < 1.).then(|| (((frame - self.placed_at(k)) as f32 / CARD_RISE as f32).min(1.), together))
    }
    /// The seconds into the screen's own heal clip at `frame`, held at its end from `balls_go` on; None before the jingle.
    pub fn screen(&self, frame: u64) -> Option<f64> {
        (frame >= self.light_from()).then(|| (frame.min(self.balls_go()) - self.light_from()) as f64 / 60.)
    }
    /// How bright the machine's monitor is at `frame`: its flicker, three loops, from the jingle's start.
    pub fn monitor(&self, frame: u64) -> f32 {
        let Some(t) = frame.checked_sub(self.light_from()) else { return 0. };
        if t >= WAVES * WAVE {
            return 0.;
        }
        let mut t = t % WAVE;
        for (picture, length) in MONITOR {
            if t < length {
                return MONITOR_GLOW[picture];
            }
            t -= length;
        }
        0.
    }
}

/// The part of the machine's model that is its screen's glass.
pub const GLASS: &str = "com_pc_display_02";
/// Let's Go's pictures on the glass, as shares of it, read off its own frames of the heal: the side of the icon's frame (its drawing,
/// about six tenths of it, is then as high as Let's Go's), the middles of the three columns from the left and of the two rows from the top.
const PICTURE_HIGH: f32 = 0.29;
const PICTURE_COLUMNS: [f32; 3] = [0.22, 0.50, 0.79];
const PICTURE_ROWS: [f32; 2] = [0.38, 0.85];
/// A ball's width as a share of the distance from one cup to the next (Let's Go's frames).
const BALL_OF_CUPS: f32 = 0.44;

/// The box of the screen's glass in the world.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Glass {
    pub lo: [f32; 3],
    pub hi: [f32; 3],
}

/// The box around every part of `parts` (name, lowest corner, highest) that is the glass; None with none.
pub fn glass<'a>(parts: impl IntoIterator<Item = (&'a str, [f32; 3], [f32; 3])>) -> Option<Glass> {
    parts.into_iter().filter(|(name, ..)| name.starts_with(GLASS)).fold(None, |held, (_, lo, hi)| {
        let held = held.unwrap_or(Glass { lo, hi });
        Some(Glass { lo: std::array::from_fn(|i| held.lo[i].min(lo[i])), hi: std::array::from_fn(|i| held.hi[i].max(hi[i])) })
    })
}

/// Where the first `n` pictures lie on the glass, in the order their balls go down, and each one's side: just before the face of
/// the glass toward `front` (x, z: from the glass to whoever watches), left to right as he sees it.
pub fn card_boxes(g: &Glass, front: [f32; 2], n: usize) -> Vec<([f32; 3], f32)> {
    let right = [front[1], -front[0]];
    let size: [f32; 3] = std::array::from_fn(|i| g.hi[i] - g.lo[i]);
    let across = right[0].abs() * size[0] + right[1].abs() * size[2];
    let out = (front[0].abs() * size[0] + front[1].abs() * size[2]) / 2. + 0.005;
    let middle = [(g.lo[0] + g.hi[0]) / 2., (g.lo[2] + g.hi[2]) / 2.];
    (0..n.min(PLACES))
        .map(|k| {
            let a = (PICTURE_COLUMNS[k % 3] - 0.5) * across;
            let at = [middle[0] + right[0] * a + front[0] * out, g.hi[1] - PICTURE_ROWS[k / 3] * size[1], middle[1] + right[1] * a + front[1] * out];
            (at, PICTURE_HIGH * size[1])
        })
        .collect()
}

/// Where each of the first `n` pictures has drawn to when it is gone: its own clip's move, laid by the spread of its columns and
/// rows on the glass.
pub fn card_ends(g: &Glass, front: [f32; 2], n: usize) -> Vec<[f32; 3]> {
    let right = [front[1], -front[0]];
    let size: [f32; 3] = std::array::from_fn(|i| g.hi[i] - g.lo[i]);
    let across = right[0].abs() * size[0] + right[1].abs() * size[2];
    let spread = [(PICTURE_COLUMNS[2] - PICTURE_COLUMNS[0]) * across, (PICTURE_ROWS[1] - PICTURE_ROWS[0]) * size[1]];
    card_boxes(g, front, n)
        .into_iter()
        .zip(CARD_MOVES)
        .map(|((at, _), moved)| {
            let [x, y] = std::array::from_fn(|i| moved[i] / CLIP_SPREAD[i] * spread[i]);
            [at[0] + right[0] * x, at[1] + y, at[2] + right[1] * x]
        })
        .collect()
}

/// A picture's place and size: it grows at `spot` as it has `rise`n, and draws to `end` growing small as it goes `together`
/// (both 0 to 1).
pub fn card_pose(spot: [f32; 3], end: [f32; 3], rise: f32, together: f32) -> ([f32; 3], f32) {
    (std::array::from_fn(|i| spot[i] + (end[i] - spot[i]) * together), rise * (1. - together))
}

/// The floor of the screen's shell (walls and a back, no floor): flat at its foot, from its back to the glass, so that an eye above
/// looks at the screen's own colour and not under the room.
pub fn shell_floor(shell: &Glass, glass: &Glass) -> Glass {
    let y = shell.lo[1];
    Glass { lo: [shell.lo[0].min(glass.lo[0]), y, shell.lo[2].min(glass.lo[2])], hi: [shell.hi[0].max(glass.hi[0]), y, shell.hi[2].max(glass.hi[2])] }
}

/// How wide a ball stands in the machine's cups, told by the first two of its places; None with fewer.
pub fn ball_width(places: &[[f32; 3]]) -> Option<f32> {
    let [a, b] = [places.first()?, places.get(1)?];
    Some(BALL_OF_CUPS * (a[0] - b[0]).hypot(a[2] - b[2]))
}

/// The time the machine's screen clip stands at: the effect's own while it runs (`running`), then held at its end while the
/// nurse's script goes on (`script_on`); None at rest.
pub fn screen_time(running: Option<f64>, script_on: bool) -> Option<f64> {
    running.or(script_on.then_some(f64::MAX))
}

/// The healing machine of a map: where its top lies on the plan, and the side it faces.
#[derive(Clone, Debug, PartialEq)]
pub struct Machine {
    pub rect: Rect,
    pub front: Side,
}

/// The `n` places (map x, z) the balls stand on: two rows of three across the machine's top, the row farthest from its front
/// first (FireRed's pairs start at the top of the machine) and each row from the player's left to the right (looking at the machine from its front).
pub fn places(m: &Machine, n: usize) -> Vec<[f32; 2]> {
    let [cx, cz] = m.rect.centre();
    let [w, d] = m.rect.size();
    let front = m.front.step();
    let front = [front.0 as f32, front.1 as f32];
    // The player looks the other way from the front: his right hand.
    let right = [front[1], -front[0]];
    let across = right[0].abs() * w + right[1].abs() * d;
    let deep = front[0].abs() * w + front[1].abs() * d;
    (0..n.min(PLACES))
        .map(|k| {
            let (row, col) = ((k / 3) as f32, (k % 3) as f32);
            let (a, b) = ((col - 1.) * CUP_PITCH.min(across * 0.3), (row - 0.5) * CUP_PITCH.min(deep * 0.45));
            [cx + right[0] * a + front[0] * b, cz + right[1] * a + front[1] * b]
        })
        .collect()
}

/// The way a person at `from` faces to look at `to`: the longer way of the two, as FireRed's four facings go.
pub fn facing_toward(from: [f32; 2], to: [f32; 2]) -> Cell {
    let (dx, dz) = (to[0] - from[0], to[1] - from[1]);
    if dx.abs() >= dz.abs() { Cell(if dx < 0. { -1 } else { 1 }, 0) } else { Cell(0, if dz < 0. { -1 } else { 1 }) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Service, World};

    fn world() -> World {
        World::load(&crate::game_data("world.json")).unwrap()
    }

    /// field_effect.c: the first ball at frame 0 and one more every 25, the jingle 32 after the last, three waves of 32,
    /// the last flash 24, 30 held; a team of one has no wait for a second ball and of six the last stands at 125.
    /// Let's Go's screen: a card flies up with each ball (pc_poke01 to 06, five frames at 30 a second), the screen's own clip runs from the
    /// jingle (pc_machine_s, 60 frames) while the cards draw together and fade (pc_poke_s), and all is at rest again with the balls.
    #[test]
    fn a_card_flies_up_with_each_ball_and_the_screen_runs_from_the_jingle() {
        let t = Timeline::new(3);
        assert_eq!(t.card(0, 1), None, "the second card waits for its ball");
        assert_eq!(t.card(t.placed_at(1), 1), Some((0., 0.)), "under the machine");
        assert_eq!(t.card(t.placed_at(1) + CARD_RISE / 2, 1), Some((0.5, 0.)));
        assert_eq!(t.card(t.placed_at(1) + CARD_RISE, 1), Some((1., 0.)), "at its place");
        let j = t.light_from();
        // (the cards' own clip, pc_poke_s: held at their places with their full size to its frame 54 of 60 at 30 a second, gone at 59)
        assert_eq!(t.card(j + 108, 0), Some((1., 0.)), "still at its place, whole");
        assert_eq!(t.card(j + 113, 0), Some((1., 0.5)), "half way out");
        assert_eq!(t.card(j + 118, 0), None, "gone");
        // It breathes while it waits: 1.07 every sixth of a second, to frame 40 of the clip.
        assert!((card_bounce(10) - 1.07).abs() < 1e-5 && (card_bounce(20) - 1.).abs() < 1e-5 && (card_bounce(30) - 1.07).abs() < 1e-5);
        assert_eq!((card_bounce(80), card_bounce(90), card_bounce(105)), (1., 1., 1.));
        // And fades as it goes: the file's alpha is the smooth step.
        assert_eq!((card_alpha(0.), card_alpha(1.)), (1., 0.));
        assert!((card_alpha(0.2) - 0.896).abs() < 1e-5 && (card_alpha(0.8) - 0.104).abs() < 1e-5);
        assert_eq!(t.card(10, 3), None, "no card without a member");
        assert_eq!(t.screen(j - 1), None);
        assert_eq!(t.screen(j), Some(0.));
        assert_eq!(t.screen(j + 90), Some(1.5));
        // (the adopted design: the screen stays at its last picture, blue, and is not set back with the balls)
        assert_eq!((t.screen(t.balls_go()), t.screen(t.balls_go() + 1)), (Some(2.5), Some(2.5)), "held at the clip's end");
    }

    #[test]
    fn the_step_table_follows_the_frame_counts_of_firered() {
        let one = Timeline::new(1);
        assert_eq!((one.balls(0), one.light_from(), one.balls_go()), (1, 32, 32 + 96 + 24 + 30));
        let six = Timeline::new(6);
        assert_eq!((six.placed_at(5), six.light_from(), six.balls_go()), (125, 157, 157 + 150));
        // (the adopted design: the balls stay in their cups until the effect ends)
        assert_eq!((six.balls(24), six.balls(25), six.balls(125), six.balls(306), six.balls(308)), (1, 2, 6, 6, 6));
        // A team of none or of nine is the effect for one or for six.
        assert_eq!((Timeline::new(0).mons, Timeline::new(9).mons), (1, 6));
        // No light before the jingle; the monitor flickers three loops of 32 from it and then is dark.
        let three = Timeline::new(3);
        let start = three.light_from();
        assert_eq!(start, 82);
        assert_eq!((three.glow(start - 1, 0), three.monitor(start - 1)), (0., 0.));
        assert!(three.monitor(start + 12) > 0.7 && three.monitor(start + 12 + 32) == three.monitor(start + 12));
        assert_eq!(three.monitor(start + 96), 0.);
        // The glow of the last flash ends at full and is held until the balls go.
        assert_eq!((three.glow(start + 96 + 24, 1), three.glow(three.balls_go() - 1, 2)), (1., 1.));
        assert_eq!(three.glow(three.balls_go(), 0), 0.);
    }

    /// The screen's glass is the box of the model's own part of that name, whatever else the machine holds.
    #[test]
    fn the_glass_is_the_box_of_the_machines_own_glass_part() {
        let parts = [("com_pc_display_01", [-2.1, 0.6, -0.1], [2.1, 2.9, 0.1]), ("com_pc_display_02.a", [-1.9, 0.9, 0.04], [0., 2.7, 0.04]),
            ("com_pc_display_02.b", [0., 0.8, 0.04], [1.9, 2.6, 0.04])];
        assert_eq!(glass(parts), Some(Glass { lo: [-1.9, 0.8, 0.04], hi: [1.9, 2.7, 0.04] }));
        assert_eq!(glass([parts[0]]), None);
    }

    /// The screen's shell has walls and no floor, so from above an eye looks under it: a floor lies at its foot, from its back to the glass.
    #[test]
    fn a_floor_closes_the_screens_shell_from_its_back_to_the_glass() {
        let shell = Glass { lo: [-3., -1., -2.7], hi: [3., 4., -1.] };
        let pane = Glass { lo: [-2., 1., 0.04], hi: [2., 3., 0.04] };
        assert_eq!(shell_floor(&shell, &pane), Glass { lo: [-3., -1., -2.7], hi: [3., -1., 0.04] });
    }

    /// Let's Go's pictures lie flat on the glass, each whole inside it: square, its drawing as high as Let's Go's (the icon's frame 0.29
    /// of the glass), three columns and two rows.
    #[test]
    fn six_pictures_lie_whole_on_the_glass() {
        let g = Glass { lo: [-2., 1., 0.], hi: [2., 3., 0.] };
        let got = card_boxes(&g, [0., 1.], 6);
        assert_eq!(got.len(), 6);
        for (centre, side) in &got {
            assert!((side - 0.58).abs() < 1e-5, "0.29 of 2");
            assert!(centre[0] - side / 2. >= g.lo[0] && centre[0] + side / 2. <= g.hi[0] && centre[1] - side / 2. >= g.lo[1] && centre[1] + side / 2. <= g.hi[1]);
            assert!(centre[2] > 0. && centre[2] < 0.02, "just before the glass");
        }
        let near = |a: f32, b: f32| (a - b).abs() < 1e-5;
        // columns 0.22, 0.50, 0.79 of the width from the left, rows 0.38 and 0.85 of the height from the top
        assert!(near(got[0].0[0], -1.12) && near(got[1].0[0], 0.) && near(got[2].0[0], 1.16) && near(got[0].0[1], 2.24) && near(got[3].0[1], 1.3));
        assert!(near(got[3].0[0], got[0].0[0]), "the second row under the first");
        // a machine turned to face east: left is then south
        let turned = card_boxes(&Glass { lo: [0., 1., -2.], hi: [0., 3., 2.] }, [1., 0.], 1);
        assert!(near(turned[0].0[2], 1.12) && turned[0].0[0] > 0.);
    }

    /// Each card ends where its own clip's last key has it, by shares of the file's column spread (187.6) and row spread (86.1):
    /// the two rows end at different heights.
    #[test]
    fn each_card_ends_where_its_own_clip_has_it() {
        let g = Glass { lo: [-2., 1., 0.], hi: [2., 3., 0.] };
        let (from, ends) = (card_boxes(&g, [0., 1.], 6), card_ends(&g, [0., 1.], 6));
        assert_eq!(ends.len(), 6);
        let near = |a: f32, b: f32| (a - b).abs() < 1e-3;
        assert!(near(ends[0][0], -0.2182) && near(ends[0][1], 1.8164), "{:?}", ends[0]);
        assert!(near(ends[3][1], 1.5129) && near(ends[0][1] - ends[3][1], 0.3035), "{:?}", ends[3]);
        assert!(near(ends[1][0], from[1].0[0] - 0.017) && near(ends[2][0], from[2].0[0] - 0.9528) && ends[0][2] == from[0].0[2]);
    }

    /// A picture grows at its place as it comes, and at the end draws to the middle and grows small: nothing fades.
    #[test]
    fn a_picture_comes_and_goes_by_its_size_alone() {
        let (spot, middle) = ([2., 2., 0.], [0., 1., 0.]);    // `middle`: where this card ends
        assert_eq!(card_pose(spot, middle, 0., 0.), (spot, 0.));
        assert_eq!(card_pose(spot, middle, 1., 0.), (spot, 1.));
        assert_eq!(card_pose(spot, middle, 1., 0.5), ([1., 1.5, 0.], 0.5), "half way to its own end");
    }

    /// Let's Go's ball is 0.44 of the distance from one cup to the next.
    #[test]
    fn a_ball_is_its_share_of_the_cups_distance() {
        let w = ball_width(&[[0., 0.7, 0.6], [1., 0.7, 0.6], [2., 0.7, 0.6]]).expect("two cups");
        assert!((w - 0.44).abs() < 1e-6);
        assert_eq!(ball_width(&[[0.; 3]]), None);
    }

    /// Past the effect's own frames the screen stays at its end while the nurse's script runs, and rests when it is over.
    #[test]
    fn the_screen_stays_blue_until_her_script_ends() {
        assert_eq!(screen_time(Some(1.), true), Some(1.));
        assert_eq!(screen_time(None, true), Some(f64::MAX));
        assert_eq!(screen_time(None, false), None);
    }

    /// Each ball's wave is a rising glow that falls at its end, a step behind the ball before.
    #[test]
    fn the_glow_rises_in_waves_and_every_ball_lags_the_one_before() {
        // The fourth ball (lag 0) starts dark and is at the full glow in the wave's last step; the first (lag 3) is there first.
        let t = Timeline::new(4);
        let s = t.light_from();
        assert_eq!(t.glow(s, 3), 0.);
        assert_eq!(t.glow(s + 3 * STEP, 3), 1.);
        assert_eq!(t.glow(s, 0), 1.);
        assert!(t.glow(s, 0) > t.glow(s, 1) && t.glow(s, 1) > t.glow(s, 2) && t.glow(s, 2) > t.glow(s, 3));
        assert!((0..96).all(|f| (0..4).all(|k| (0.0..=1.0).contains(&t.glow(s + f, k)))));
    }

    #[test]
    fn six_places_stand_in_two_rows_of_three_inside_the_machine() {
        let m = Machine { rect: Rect { lo: [3.04, 1.04], hi: [4.96, 1.96] }, front: Side::South };
        let p = places(&m, 6);
        assert_eq!(p.len(), 6);
        // Facing north from the south front the player's right is east: left to right is west to east, back row (north) first.
        assert!(p[0][0] < p[1][0] && p[1][0] < p[2][0] && (p[0][1] - p[2][1]).abs() < 1e-6);
        assert!(p[0][1] < p[3][1] && (p[0][0] - p[3][0]).abs() < 1e-6);
        assert!(p.iter().all(|a| a[0] > m.rect.lo[0] + 0.15 && a[0] < m.rect.hi[0] - 0.15 && a[1] > m.rect.lo[1] + 0.1 && a[1] < m.rect.hi[1] - 0.1));
        // A team of three fills the first row; the machine turned to face east lays the same places across its depth.
        assert_eq!(places(&m, 3), p[..3].to_vec());
        // One to six: that many places, in the same order, a cup's pitch apart (more than a true-size ball is wide).
        for n in 1..=6 {
            assert_eq!(places(&m, n), p[..n].to_vec());
        }
        assert!((p[1][0] - p[0][0] - CUP_PITCH).abs() < 1e-5 && (p[3][1] - p[0][1] - CUP_PITCH).abs() < 1e-5);
        assert!(CUP_PITCH > 2. * 0.0423, "neighbouring balls do not touch");
        let east = Machine { rect: Rect { lo: [1.04, 3.04], hi: [1.96, 4.96] }, front: Side::East };
        let q = places(&east, 6);
        // Facing east the player's right hand is north, so left to right runs from south to north.
        assert!(q[0][1] > q[1][1] && q[1][1] > q[2][1] && q[0][0] < q[3][0]);
    }

    #[test]
    fn a_nurse_turns_to_the_machine_the_long_way() {
        assert_eq!(facing_toward([5., 2.], [3., 2.]), Cell(-1, 0));
        assert_eq!(facing_toward([5., 2.], [5.5, 4.]), Cell(0, 1));
    }

}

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
/// The cards draw together and fade over these frames from the jingle (pc_poke_s: 60 frames at 30 a second).
pub const CARD_GO: u64 = 120;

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
    /// How many balls stand on the machine at `frame` (all of them go when the effect lets them go).
    pub fn balls(&self, frame: u64) -> usize {
        if frame >= self.balls_go() {
            return 0;
        }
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
        let together = frame.checked_sub(self.light_from()).map_or(0., |t| t as f32 / CARD_GO as f32);
        (together < 1.).then(|| (((frame - self.placed_at(k)) as f32 / CARD_RISE as f32).min(1.), together))
    }
    /// The seconds into the screen's own heal clip at `frame`; None while the screen rests.
    pub fn screen(&self, frame: u64) -> Option<f64> {
        (frame >= self.light_from() && frame < self.balls_go()).then(|| (frame - self.light_from()) as f64 / 60.)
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

/// The healing machine of a map: where its top lies on the plan, and the side it faces.
#[derive(Clone, Debug, PartialEq)]
pub struct Machine {
    pub rect: Rect,
    pub front: Side,
}

/// The kind FireRed's metatiles of the machine have in the kind table (room-kinds.json, from the map's own blocks).
const KIND: &str = "healing machine";

/// The healing machine the person at `near` (the nurse) uses, for every Center by one rule:
/// - in a Center built from Let's Go's things, the plan's piece of that kind nearest to her (its rect and its front);
/// - in a Center still drawn as FireRed's blocks (the plan has no such piece there: a room with no Let's Go machine has its
///   counter over those cells), the blocks the map has for the machine: the group of its metatiles nearest to her, the
///   row of it nearest the player (the counter's side, a Center's south) as the top, facing south;
/// - for a nurse in a room that has none of either (the Trainer Tower's lobby), the two cells to her left: EventScript_PkmnCenterNurse turns
///   her WalkInPlaceFasterLeft to the machine, and FireRed draws the effect at the fixed screen place beside the nurse's counter
///   (FldEff_PokecenterHeal, field_effect.c 756-769), so the balls rest there, facing south, as at every Center.
/// Always a machine for a nurse.
pub fn machine(map: &Map, near: Cell) -> Option<Machine> {
    let beside = || Machine { rect: Rect { lo: [near.0 as f32 - 2.5, near.1 as f32 - 0.5], hi: [near.0 as f32 - 0.5, near.1 as f32 + 0.5] }, front: Side::South };
    let here = [near.0 as f32, near.1 as f32];
    let far = |r: &Rect| {
        let c = r.centre();
        (c[0] - here[0]).powi(2) + (c[1] - here[1]).powi(2)
    };
    crate::furniture_plan::plan(map)
        .pieces
        .iter()
        .filter(|p| p.kind == KIND)
        .min_by(|a, b| far(&a.rect).total_cmp(&far(&b.rect)))
        .map(|p| Machine { rect: p.rect, front: p.front })
        .or_else(|| blocks(map).into_iter().map(|rect| Machine { rect, front: Side::South }).min_by(|a, b| far(&a.rect).total_cmp(&far(&b.rect))))
        .or_else(|| Some(beside()))
}

/// The machines FireRed's blocks make: for each group of touching cells whose metatile is the machine's, the row of it
/// nearest the south as a rectangle.
fn blocks(map: &Map) -> Vec<Rect> {
    let kinds = crate::cell_kinds::kinds();
    let cells: Vec<Cell> = (0..map.height() as i32)
        .flat_map(|z| (0..map.width() as i32).map(move |x| Cell(x, z)))
        .filter(|c| kinds.by_metatile.get(&crate::cell_kinds::metatile(map, *c)).is_some_and(|k| k == KIND))
        .collect();
    let mut left = cells.clone();
    let mut out = Vec::new();
    while let Some(first) = left.pop() {
        let mut group = vec![first];
        let mut i = 0;
        while i < group.len() {
            let c = group[i];
            i += 1;
            let (near, rest): (Vec<Cell>, Vec<Cell>) = left.iter().copied().partition(|o| (o.0 - c.0).abs() + (o.1 - c.1).abs() == 1);
            left = rest;
            group.extend(near);
        }
        let row = group.iter().map(|c| c.1).max().unwrap_or(0);
        let low = |c: &&Cell| c.1 == row;
        let (x0, x1) = (group.iter().filter(low).map(|c| c.0).min().unwrap_or(0), group.iter().filter(low).map(|c| c.0).max().unwrap_or(0));
        out.push(Rect { lo: [x0 as f32 - 0.5, row as f32 - 0.5], hi: [x1 as f32 + 0.5, row as f32 + 0.5] });
    }
    out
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

/// BL-3269: the height each ball's bottom stands at: the machine's own surface at its place (the Let's Go machine has a back panel
/// and a tray that falls toward its front, so its highest point is no place for a ball), `top` where the machine's surface is not
/// known (an import from before, or a machine that is only FireRed's picture on its block).
pub fn heights(m: &Machine, tops: Option<&crate::furniture_plan::Tops>, spots: &[[f32; 2]], top: f32) -> Vec<f32> {
    spots
        .iter()
        .map(|at| tops.map_or(top, |t| {
            let (u, v) = crate::furniture_plan::piece_uv(&m.rect, m.front, *at);
            t.at(u, v)
        }))
        .collect()
}

/// The piece of furniture the machine's places lie over when the plan has no machine piece of its own (a Center built from Let's Go's
/// things whose nurse's counter stands on the machine's cells, as Pewter's and Route 4's): the balls rest on ITS surface, never on the
/// floor under it. None where the machine is a piece, or nothing stands there (a Center drawn as FireRed's flat blocks).
pub fn piece_under<'a>(plan: &'a crate::furniture_plan::Plan, m: &Machine) -> Option<&'a crate::cell_kinds::Piece> {
    if plan.pieces.iter().any(|p| p.kind == KIND) {
        return None;
    }
    plan.pieces.iter().filter(|p| p.class == crate::cell_kinds::Class::Piece).max_by(|a, b| cover(a, m).total_cmp(&cover(b, m))).filter(|p| cover(p, m) > 0.)
}

fn cover(p: &crate::cell_kinds::Piece, m: &Machine) -> f32 {
    p.cells.iter().map(|c| m.rect.covers(*c)).sum()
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
        assert_eq!(t.card(j + CARD_GO / 2, 0), Some((1., 0.5)), "half way to the middle");
        assert_eq!(t.card(j + CARD_GO, 0), None, "gone");
        assert_eq!(t.card(10, 3), None, "no card without a member");
        assert_eq!(t.screen(j - 1), None);
        assert_eq!(t.screen(j), Some(0.));
        assert_eq!(t.screen(j + 90), Some(1.5));
        assert_eq!(t.screen(t.balls_go()), None, "at rest with the balls gone");
    }

    #[test]
    fn the_step_table_follows_the_frame_counts_of_firered() {
        let one = Timeline::new(1);
        assert_eq!((one.balls(0), one.light_from(), one.balls_go()), (1, 32, 32 + 96 + 24 + 30));
        let six = Timeline::new(6);
        assert_eq!((six.placed_at(5), six.light_from(), six.balls_go()), (125, 157, 157 + 150));
        assert_eq!((six.balls(24), six.balls(25), six.balls(125), six.balls(306), six.balls(307)), (1, 2, 6, 6, 0));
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

    /// BL-3269: the balls stand on the machine's surface where each is, whichever way the machine faces: a back panel and a tray that
    /// falls toward the front put the back row higher than the front row, never every ball at the highest point.
    #[test]
    fn every_ball_stands_on_the_machines_surface_at_its_place() {
        // Seven rows from the back panel (0.95) down to the front (0.52), as Let's Go's machine is made.
        let rows = [0.95, 0.93, 0.75, 0.63, 0.59, 0.56, 0.52];
        let tops = crate::furniture_plan::Tops { nx: 2, nz: 7, h: rows.iter().flat_map(|r| [*r, *r]).collect() };
        for (side, rect) in [
            (Side::South, Rect { lo: [3.04, 1.04], hi: [4.96, 1.96] }),
            (Side::North, Rect { lo: [3.04, 1.04], hi: [4.96, 1.96] }),
            (Side::East, Rect { lo: [1.04, 3.04], hi: [1.96, 4.96] }),
            (Side::West, Rect { lo: [1.04, 3.04], hi: [1.96, 4.96] }),
        ] {
            let m = Machine { rect, front: side };
            let spots = places(&m, 6);
            let level = heights(&m, Some(&tops), &spots, 0.95);
            // The first three are the back row (farthest from the front), the last three the front row.
            let (back, front) = (level[..3].iter().cloned().fold(f32::MAX, f32::min), level[3..].iter().cloned().fold(f32::MIN, f32::max));
            assert!(back > front + 0.05, "{side:?}: the back row {back} is higher than the front row {front}");
            assert!(level.iter().all(|h| (0.52..=0.95).contains(h)), "{side:?}: {level:?}");
            assert!(level[..3].windows(2).all(|w| (w[0] - w[1]).abs() < 1e-4), "a row is level across");
            // Without the machine's surface every ball keeps the one height.
            assert_eq!(heights(&m, None, &spots, 0.945), vec![0.945; 6]);
        }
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

    /// The rule holds for every nurse the game has, in a Center drawn from Let's Go's things or from FireRed's blocks:
    /// the machine is found beside her, on the plan, with room for six places.
    #[test]
    fn every_nurse_in_the_game_has_a_machine_on_the_plan() {
        let w = world();
        let mut nurses = 0;
        for m in &w.maps {
            for n in m.npcs.iter().filter(|n| n.graphics == "OBJ_EVENT_GFX_NURSE" && m.service(n) == Some(Service::Heal)) {
                nurses += 1;
                let found = machine(m, n.at).unwrap_or_else(|| panic!("{}: no healing machine for the nurse at {:?}", m.source, n.at));
                let c = found.rect.centre();
                assert!((c[0] - n.at.0 as f32).abs() <= 6. && (c[1] - n.at.1 as f32).abs() <= 6., "{}: machine at {c:?}, nurse {:?}", m.source, n.at);
                let [w, d] = found.rect.size();
                assert!(w.max(d) >= 0.9, "{}: a machine {w} by {d}", m.source);
            }
        }
        assert!(nurses > 0, "no nurse in the game");
    }

    /// Every Pokemon Center is built from Let's Go's things, so none is drawn as FireRed's blocks any more: One Island's, the last one (its
    /// machine's glass and cables had no kind), is built since rooms-sevii-by-rule. (The test this replaces checked the machine on FireRed's
    /// blocks of a Center not built; no such Center is left. A built Center's machine piece is `every_room_with_a_nurse_draws_a_healing_machine_under_the_balls`'s.)
    #[test]
    fn every_center_is_built() {
        let w = world();
        let centers: Vec<&Map> = w.maps.iter().filter(|m| m.source.ends_with("_PokemonCenter_1F")).collect();
        assert!(!centers.is_empty(), "no Center in the world");
        let blocks: Vec<&str> = centers.iter().filter(|m| !crate::furniture_plan::built(m)).map(|m| m.source.as_str()).collect();
        assert!(blocks.is_empty(), "Centers still drawn as FireRed's blocks: {blocks:?}");
    }

    /// 0.17.2 (C7, the owner's find: three balls floating over the counter and no machine drawn in Pewter's Center): in every room with a
    /// healing nurse the balls stand on a machine that is drawn. A room built from Let's Go's things has the plan's "healing machine" piece
    /// (and so its model); a room still drawn as FireRed's blocks has FireRed's own machine blocks. One rule for a room that has neither: FireRed
    /// draws the heal effect's monitor and balls as sprites at a fixed screen place (FldEff_PokecenterHeal, field_effect.c 756-769: first ball
    /// 93,36, monitor 128,24) and the nurse's script is the shared EventScript_PkmnCenterNurse (data/scripts/pkmn_center_nurse.inc 24-25:
    /// `dofieldeffect FLDEFF_POKECENTER_HEAL`, `waitfieldeffect`), called by the Trainer Tower lobby's nurse too
    /// (data/maps/TrainerTower_Lobby/scripts.inc 96-100); the effect needs no machine block, so such a room has none and the game puts the balls at
    /// the place beside the nurse (`heal_scene::machine`'s last answer). A room with a Pokemon Center's own nurse script is never that room.
    #[test]
    fn every_room_with_a_nurse_draws_a_healing_machine_under_the_balls() {
        let w = world();
        let (mut built_rooms, mut block_rooms, mut named) = (0, 0, 0);
        for m in &w.maps {
            for n in m.npcs.iter().filter(|n| n.graphics == "OBJ_EVENT_GFX_NURSE" && m.service(n) == Some(Service::Heal)) {
                if !crate::furniture_plan::built(m) && blocks(m).is_empty() && crate::furniture_plan::plan(m).pieces.iter().all(|p| p.kind != KIND) {
                    // The decomp's own case (the doc above): no machine anywhere in the room, the effect's sprites at the fixed place beside the nurse.
                    assert!(!n.script.contains("PokemonCenter"), "{}: a Pokemon Center's nurse in a room with no machine drawn", m.source);
                    let got = machine(m, n.at).unwrap_or_else(|| panic!("{}: no place for the balls", m.source));
                    let (x, y) = (n.at.0 as f32, n.at.1 as f32);
                    assert!(got.rect.lo == [x - 2.5, y - 0.5] && got.rect.hi == [x - 0.5, y + 0.5], "{}: the balls rest beside the nurse: {got:?}", m.source);
                    named += 1;
                    continue;
                }
                if crate::furniture_plan::built(m) {
                    built_rooms += 1;
                    assert!(crate::furniture_plan::plan(m).pieces.iter().any(|p| p.kind == KIND), "{}: a built Center with a nurse and no healing machine piece", m.source);
                    // 0.17.2: the PC terminal beside the nurse's counter is drawn too (the owner: the Cerulean Center's machine and PC look great; the
                    // others' were broken). Which part draws them is tools/letsgo/test_center_pieces.py's (the Cerulean Center's, in every Center).
                    assert!(crate::furniture_plan::plan(m).pieces.iter().any(|p| p.kind == "PC"), "{}: a built Center with a nurse and no PC piece", m.source);
                } else {
                    block_rooms += 1;
                    assert!(!blocks(m).is_empty(), "{}: a room with a nurse and no machine drawn (no piece, no FireRed blocks)", m.source);
                }
            }
        }
        println!("nurse rooms: {built_rooms} built with a machine piece, {block_rooms} drawn as FireRed's blocks with a machine, {named} named");
        assert!(built_rooms >= 6, "{built_rooms} built nurse rooms");
    }

    #[test]
    fn viridians_nurse_looks_toward_the_machine_beside_her() {
        let w = world();
        let m = w.maps.iter().find(|m| m.source == "ViridianCity_PokemonCenter_1F").unwrap();
        let nurse = m.npcs.iter().find(|n| m.service(n) == Some(Service::Heal)).unwrap();
        let found = machine(m, nurse.at).unwrap();
        let c = found.rect.centre();
        // FireRed turns her left (Common_Movement_WalkInPlaceFasterLeft) there.
        assert_eq!(facing_toward([nurse.at.0 as f32, nurse.at.1 as f32], c), Cell(-1, 0), "machine at {c:?}, nurse {:?}", nurse.at);
    }

    /// Every Center (if any is left) whose plan has no machine piece (the nurse's counter stands on the machine's cells) puts its balls over the
    /// counter: the piece under the machine is found, and the six places lie inside it, so the balls rest on its top.
    #[test]
    fn a_center_with_a_counter_over_its_machine_rests_the_balls_on_the_counter() {
        let w = world();
        let mut found_any = 0;
        for m in &w.maps {
            for n in m.npcs.iter().filter(|n| n.graphics == "OBJ_EVENT_GFX_NURSE" && m.service(n) == Some(Service::Heal)) {
                let (plan, mach) = (crate::furniture_plan::plan(m), machine(m, n.at).unwrap());
                let Some(under) = piece_under(&plan, &mach) else { continue };
                found_any += 1;
                for at in places(&mach, PLACES) {
                    assert!(at[0] > under.rect.lo[0] && at[0] < under.rect.hi[0] && at[1] > under.rect.lo[1] && at[1] < under.rect.hi[1], "{}: ball place {at:?} is off the {} {:?}", m.source, under.kind, under.rect);
                }
            }
        }
        // 0.17.2: every built Center draws its machine now (Pewter's and Route 4's no longer have a counter over it), so none may be left; the rule
        // stays for a room whose machine part is ever missing.
        println!("Centers with a counter over their machine: {found_any}");
    }
}

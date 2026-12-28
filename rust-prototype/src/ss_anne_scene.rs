//! The S.S. ANNE leaving (0.13.0): the tasks and sprites of FireRed's `DoSSAnneDepartureCutscene` (src/ss_anne.c), frame for
//! frame, as pure rules. ss_anne_screen.rs draws the ship, its wake and its smoke from them; field_screen.rs starts the scene
//! at the special and holds the script (`waitstate`) until it is over.
//!
//! FireRed's frames (sixtieths of a second; the tasks run first in a frame, then the sprites' callbacks):
//! - `DoSSAnneDepartureCutscene`: SE_SS_ANNE_HORN at once, a task that waits 50 frames (Task_SSAnneInit: `--data[0] == 0` from 50).
//! - then the wake sprite is made behind the boat (CreateWakeBehindBoat: the boat's x plus 80 pixels) and Task_SSAnneRun runs
//!   from the next frame: each frame `data[1]++` and `data[2]++`; at `data[1] == 70` a smoke sprite is made over the funnel
//!   (CreateSmokeSprite: the boat's x plus 49 pixels, only when that x is not below -32) and the count starts over; when the
//!   boat's x plus its x2 is below -120 pixels the horn sounds again and the task finishes, else the boat's x2 is set to
//!   `-(data[2] / 5)` (a fifth of a pixel a frame; the position it reads is the one the frame before set).
//! - Task_SSAnneFinish waits 40 frames (`++data[3] == 40`), frees the wake and the smoke and enables the script again.
//! - the wake (WakeSpriteCallback) follows the boat's x plus 80, with its own x2 of `data[0] / 6` growing to 22 pixels, and is
//!   destroyed when its x plus x2 is below -18; the smoke (SmokeSpriteCallback) drifts right by `data[0] / 4` pixels and is
//!   destroyed when its animation ends (four pictures of 10, 20, 20 and 30 frames).
//!
//! Every position here is in the GBA screen's pixels, as FireRed counts them (16 to a tile), measured from the boat's own
//! place at the start; the screen turns them into tiles. The boat's x on the screen at the start is the one a camera on the
//! player gives it: the screen's middle (120) plus 16 for each tile the boat's cell lies right of the player's.

/// SE_SS_ANNE_HORN (include/constants/songs.h).
pub const SE_SS_ANNE_HORN: u16 = 249;
/// Task_SSAnneInit's wait, in frames.
pub const INIT_FRAMES: u32 = 50;
/// A smoke sprite is made this often (frames).
pub const SMOKE_EVERY: u32 = 70;
/// Let's Go's own funnel smoke of her leaving scene (`ev0440`), as the world's maker writes it into `effects.json`.
pub const SMOKE_EFFECT: &str = "ev0440_ShipSmoke";

/// That smoke at her funnel, as the made world's effects are played.
pub fn smoke_effect(funnel: [f32; 3]) -> crate::world_effects::Placed {
    crate::world_effects::Placed { name: SMOKE_EFFECT.to_owned(), at: funnel, turn: 0., scale: [1.; 3] }
}

/// Let's Go's own water at her side and behind her in that scene.
pub const WAKE_EFFECT: &str = "ev0440_WaterSplash";

/// How far under the effect's own place its lowest water lies (the particle file's emitters: the stern's and the sides', metres).
pub const WAKE_UNDER: f32 = 0.9;

/// Where Let's Go's leaving scene puts that water along her hull, from her model's middle (cells, toward her bow): its
/// `ev0440_ship.bseq` stands the emitter at x -12 from her ship's origin, whose hull runs from -16.6 to 9.7.
pub const WAKE_ALONG: f32 = -8.55;

/// That water along her hull and astern of it, turned as she is and laid on the sea: her model stands sunk to its water line, so at
/// the model's own place every part of it was born under the water.
pub fn wake_effect(ship: [f32; 3], turn: f32, sea: f32) -> crate::world_effects::Placed {
    let (sin, cos) = turn.sin_cos();
    let at = [ship[0] + WAKE_ALONG * cos, sea + WAKE_UNDER, ship[2] - WAKE_ALONG * sin];
    crate::world_effects::Placed { name: WAKE_EFFECT.to_owned(), at, turn, scale: [1.; 3] }
}

/// Task_SSAnneFinish's wait, in frames.
pub const FINISH_FRAMES: u32 = 40;
/// The boat has gone when its x on the screen is below this (pixels).
pub const GONE_BELOW: i32 = -120;
/// The boat moves one pixel every this many frames.
pub const BOAT_FRAMES_PER_PIXEL: u32 = 5;
/// Where the wake is made behind the boat's x, and the smoke over it (pixels).
pub const WAKE_BEHIND: i32 = 80;
pub const SMOKE_OVER: i32 = 49;
/// A smoke sprite is made only when its x is not below this.
pub const SMOKE_FROM: i32 = -32;
/// The wake spreads at one pixel every 6 frames, up to this many pixels; it is gone when its x is below `WAKE_GONE_BELOW`.
pub const WAKE_SPREAD_FRAMES: u32 = 6;
pub const WAKE_SPREAD_MAX: i32 = 22;
pub const WAKE_GONE_BELOW: i32 = -18;
/// The smoke drifts one pixel every this many frames, and lasts the four pictures of sSmokeAnim: 10 + 20 + 20 + 30.
pub const SMOKE_DRIFT_FRAMES: u32 = 4;
pub const SMOKE_LIFE: u32 = 10 + 20 + 20 + 30;
/// The GBA screen's middle, where a camera on the player puts the player's tile (pixels), and a tile's size.
pub const SCREEN_MIDDLE: i32 = 120;
pub const TILE: i32 = 16;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Phase {
    #[default]
    Idle,
    Init,
    Run,
    Finish,
    Done,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Wake {
    /// sprite->data[0].
    spread: u32,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Smoke {
    /// Where it was made, from the boat's own place at the start (pixels), and sprite->data[0].
    made_at: i32,
    age: u32,
}

/// What a tick asks of the caller.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Tick {
    /// The horn sounds this frame (the second one: the first is the special's own).
    pub horn: bool,
    /// The script may go on (ScriptContext_Enable).
    pub done: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Departure {
    phase: Phase,
    /// Task data[0] counting down, then data[1], data[2], data[3].
    wait: u32,
    since_smoke: u32,
    running: u32,
    finishing: u32,
    /// The boat sprite's x on the screen before it moves, and its x2 (pixels, 0 or below).
    boat_x: i32,
    x2: i32,
    wake: Option<Wake>,
    smokes: Vec<Smoke>,
}

/// The boat sprite's x on the screen when the camera is on the player: `boat` and `player` are map cells' x.
pub fn boat_screen_x(boat: i32, player: i32) -> i32 {
    SCREEN_MIDDLE + TILE * (boat - player)
}

impl Departure {
    /// `DoSSAnneDepartureCutscene`: the task is made (the horn is the caller's: `SE_SS_ANNE_HORN`).
    pub fn start(&mut self, boat_screen_x: i32) {
        *self = Departure { phase: Phase::Init, wait: INIT_FRAMES, boat_x: boat_screen_x, ..Default::default() };
    }
    /// Nothing of it is left, its boat's place included (a new map, a script cut short).
    pub fn clear(&mut self) {
        *self = Departure::default();
    }
    /// It is running: the script waits.
    pub fn active(&self) -> bool {
        matches!(self.phase, Phase::Init | Phase::Run | Phase::Finish)
    }
    /// It has begun, and ended or not.
    pub fn begun(&self) -> bool {
        self.phase != Phase::Idle
    }
    /// How far the boat has slid from its own place (pixels, 0 or below). It stays where the scene left it.
    pub fn boat_offset(&self) -> i32 {
        self.x2
    }
    /// The wake's place from the boat's own place at the start (pixels), while it exists: the boat's x plus 80 plus its own x2.
    pub fn wake_offset(&self) -> Option<i32> {
        self.wake.map(|w| self.x2 + WAKE_BEHIND + wake_x2(w))
    }
    /// The smoke's puffs: their places from the boat's own place at the start (pixels) and their age in frames.
    pub fn smoke_offsets(&self) -> Vec<(i32, u32)> {
        self.smokes.iter().map(|s| (s.made_at + (s.age / SMOKE_DRIFT_FRAMES) as i32, s.age)).collect()
    }
    /// One frame: the task, then the sprites.
    pub fn tick(&mut self) -> Tick {
        let mut out = Tick::default();
        match self.phase {
            Phase::Idle | Phase::Done => return out,
            // Task_SSAnneInit
            Phase::Init => {
                self.wait -= 1;
                if self.wait == 0 {
                    self.wake = Some(Wake { spread: 0 });
                    self.phase = Phase::Run;
                }
            }
            // Task_SSAnneRun
            Phase::Run => {
                self.since_smoke += 1;
                self.running += 1;
                if self.since_smoke == SMOKE_EVERY {
                    self.since_smoke = 0;
                    let x = self.boat_x + self.x2 + SMOKE_OVER;
                    if x >= SMOKE_FROM {
                        self.smokes.push(Smoke { made_at: self.x2 + SMOKE_OVER, age: 0 });
                    }
                }
                if self.boat_x + self.x2 < GONE_BELOW {
                    out.horn = true;
                    self.phase = Phase::Finish;
                } else {
                    self.x2 = -((self.running / BOAT_FRAMES_PER_PIXEL) as i32);
                }
            }
            // Task_SSAnneFinish
            Phase::Finish => {
                self.finishing += 1;
                if self.finishing == FINISH_FRAMES {
                    self.wake = None;
                    self.smokes.clear();
                    self.phase = Phase::Done;
                    out.done = true;
                }
            }
        }
        // The sprites' callbacks, after the tasks.
        if let Some(w) = self.wake.as_mut() {
            if (w.spread / WAKE_SPREAD_FRAMES) < WAKE_SPREAD_MAX as u32 {
                w.spread += 1;
            }
            let w = *w;
            if self.boat_x + self.x2 + WAKE_BEHIND + wake_x2(w) < WAKE_GONE_BELOW {
                self.wake = None;
            }
        }
        for s in &mut self.smokes {
            s.age += 1;
        }
        self.smokes.retain(|s| s.age < SMOKE_LIFE);
        out
    }
}

fn wake_x2(w: Wake) -> i32 {
    (w.spread / WAKE_SPREAD_FRAMES) as i32
}

#[cfg(test)]
mod tests {
    use super::*;

    /// She smokes with Let's Go's own effect of her leaving scene, at her funnel: no ball of ours.
    #[test]
    fn she_smokes_with_let_s_go_s_effect_at_her_funnel() {
        let smoke = smoke_effect([3., 8., 25.]);
        assert_eq!((smoke.name.as_str(), smoke.at, smoke.turn, smoke.scale), ("ev0440_ShipSmoke", [3., 8., 25.], 0., [1.; 3]));
    }

    /// Her wake is Let's Go's own effect of her leaving scene, no flat box of ours: on the sea (her model is sunk under it), along
    /// her hull (13 cells each way from her model's middle, the stern at its +x end, half 4.24 wide), as she stands and turned half
    /// round. BUG-5e1a7bb5: its side sheets are the file's own 3.8 from the middle line, inside her hull, which hides them as Let's Go's
    /// does; widened out of it they were a net up to her deck windows.
    #[test]
    fn her_wake_is_let_s_go_s_effect_along_her_hull_on_the_sea() {
        let (ship, sea) = ([41., -1.5, 25.], -0.5);
        // Where the file's parts lie, from the effect's place (metres): across the stern (two), along each side and its splash.
        let (stern, sides) = ([[21.2, -0.6, 0.], [21., -0.9, 0.]], [[0., -0.6, -3.8], [21., -0.6, -3.8], [11., -0.6, -4.6]]);
        for (turn, way) in [(0., 1.0_f32), (std::f32::consts::PI, -1.)] {
            let wake = wake_effect(ship, turn, sea);
            assert_eq!((wake.name.as_str(), wake.turn), ("ev0440_WaterSplash", turn));
            let (s, c) = wake.turn.sin_cos();
            let made = |[x, y, z]: [f32; 3]| {
                let [x, y, z] = [x * wake.scale[0], y * wake.scale[1], z * wake.scale[2]];
                [wake.at[0] + x * c + z * s, wake.at[1] + y, wake.at[2] + z * c - x * s]
            };
            for p in stern.map(made) {
                assert!(((p[0] - ship[0]) * way - 12.5).abs() < 1., "at her stern: {p:?}");
                assert!(p[1] > sea - 0.01 && p[1] < sea + 0.5, "on the sea: {p:?}");
            }
            let along = sides.map(made);
            assert!(along[..2].iter().all(|p| (p[2] - ship[2]).abs() < 4.), "her sheets inside her hull: {along:?}");
            assert!((along[2][2] - ship[2]).abs() > 4.24, "her splash outside it: {along:?}");
            let ahead = along.iter().map(|p| (p[0] - ship[0]) * way).fold(f32::MAX, f32::min);
            assert!(ahead <= -8., "toward her bow: {ahead}");
        }
    }

    /// A camera on the player puts a boat on the player's own tile at the screen's middle and each tile to its right 16 pixels on.
    #[test]
    fn the_boat_is_where_the_camera_puts_it() {
        assert_eq!(boat_screen_x(30, 30), 120);
        assert_eq!(boat_screen_x(30, 25), 200);
        assert_eq!(boat_screen_x(30, 33), 72);
    }

    /// FireRed's own frame counts, for a boat that starts on the screen's middle: the wait of 50, the run until the boat's
    /// x plus x2 is below -120 (the position of the frame before, so run frame k sees `-((k - 1) / 5)`: 1206 frames), the
    /// horn on that frame, the 40 of the finish; and the smoke every 70 frames while its x is not below -32 (14 puffs).
    #[test]
    fn the_ship_leaves_on_firered_s_frames() {
        let mut d = Departure::default();
        assert!(!d.active() && !d.begun());
        d.start(120);
        assert!(d.active());
        let (mut frames, mut horns, mut puffs) = (0u32, Vec::new(), 0usize);
        let mut done_at = None;
        while d.active() && frames < 10_000 {
            frames += 1;
            let t = d.tick();
            if t.horn {
                horns.push(frames);
            }
            if t.done {
                done_at = Some(frames);
            }
            // A puff is one frame old at the end of the frame it was made in, and only then.
            puffs += d.smoke_offsets().iter().filter(|p| p.1 == 1).count();
        }
        assert_eq!(horns, [50 + 1206], "the second horn is on run frame 1206, after the wait of 50");
        assert_eq!(done_at, Some(50 + 1206 + 40), "and 40 frames after it the script goes on");
        assert_eq!(puffs, 14, "run frames 70, 140 ... 980; the 15th would be over the screen's left edge");
        assert!(!d.active() && d.begun());
        assert_eq!(d.boat_offset(), -241, "it stays where the last frame that moved it left it (1205 / 5)");
        assert!(d.wake_offset().is_none() && d.smoke_offsets().is_empty(), "the wake and the smoke are freed with the task");
    }

    /// The boat creeps a fifth of a pixel a frame; the wake and the smoke are made at FireRed's offsets and go with their rules.
    #[test]
    fn the_wake_and_the_smoke_follow_firered_s_rules() {
        let mut d = Departure::default();
        d.start(120);
        for _ in 0..INIT_FRAMES {
            d.tick();
        }
        // The wake was made on the frame the wait ended, 80 pixels behind the boat's own place.
        assert_eq!(d.wake_offset(), Some(WAKE_BEHIND));
        for _ in 0..5 {
            d.tick();
        }
        // Run frame 5 sets x2 to -(5 / 5); the wake has spread one pixel (6 frames of its own).
        assert_eq!(d.boat_offset(), -1);
        assert_eq!(d.wake_offset(), Some(-1 + 80 + 1));
        // The first puff is made on run frame 70, 49 pixels from the boat, at the x2 of the frame before (-13: 69 / 5).
        for _ in 5..70 {
            d.tick();
        }
        let puffs = d.smoke_offsets();
        assert_eq!(puffs.len(), 1);
        assert_eq!(puffs[0], (-13 + 49, 1), "one frame old after the callbacks of its own frame");
        // It lasts 80 frames and drifts one pixel in four: at 79 it is still there, 19 pixels on; at 80 it is gone.
        for _ in 0..78 {
            d.tick();
        }
        assert!(d.smoke_offsets().contains(&(36 + 19, 79)), "{:?}", d.smoke_offsets());
        d.tick();
        assert!(d.smoke_offsets().iter().all(|p| p.1 < 79), "{:?}", d.smoke_offsets());
    }

    /// A boat far to the right (the player left of it) takes longer, one far to the left already below the screen's edge
    /// goes at the first run frame, and a scene cleared is gone.
    #[test]
    fn a_cleared_scene_is_nothing_and_a_far_boat_takes_longer() {
        let frames_for = |x: i32| {
            let mut d = Departure::default();
            d.start(x);
            let mut n = 0;
            while d.active() {
                n += 1;
                d.tick();
            }
            n
        };
        assert!(frames_for(200) > frames_for(120));
        assert_eq!(frames_for(-200), 50 + 1 + 40, "already gone: the horn on the first run frame, then the finish");
        let mut d = Departure::default();
        d.start(120);
        d.tick();
        d.clear();
        assert!(!d.active() && !d.begun() && d.boat_offset() == 0);
    }
}

/// Where the hull's middle is once the departure has slid her `offset_px` FireRed pixels (0 or below) from her berth: the picture's
/// offset is one tile in `TILE` pixels, times `scale` (her length over the picture's eight tiles). The ship's own entity (ss_anne_screen)
/// and the camera (S10) both stand by this, so the view follows exactly the thing that moves.
pub fn hull_middle_x(berth_middle: f32, scale: f32, offset_px: i32) -> f32 {
    berth_middle + offset_px as f32 / TILE as f32 * scale
}

/// S10 (design/SSANNE-whole-fix.md): the camera while the departure runs, framed as `exhibit.framed` frames a thing: the eye on the
/// gangway `FRAME_BACK` cells north of the player and `FRAME_UP` cells up, looking south over him at the hull's middle, which it turns
/// with as the ship slides out. Returns (eye, target) in world cells.
pub const FRAME_BACK: f32 = 9.;
pub const FRAME_UP: f32 = 6.;
pub fn departure_framing(player: (f32, f32), ship_middle: (f32, f32)) -> ((f32, f32, f32), (f32, f32, f32)) {
    ((player.0, FRAME_UP, player.1 - FRAME_BACK), (ship_middle.0, 1.0, ship_middle.1))
}

#[cfg(test)]
mod framing_tests {
    use super::*;

    /// The camera looks at the hull's middle in every frame of a whole departure (the same x the ship's entity is moved to), turning
    /// west with it from the gangway, and the eye stays where it was: on the gangway, 9 north of the player.
    #[test]
    fn the_view_follows_the_hull_through_the_whole_departure() {
        let (middle, scale, player) = (30., 26.3 / 8., (32., 13.));
        let mut d = Departure::default();
        d.start(120);
        let (mut frames, mut last, mut turned) = (0, middle, 0);
        while d.active() {
            d.tick();
            let x = hull_middle_x(middle, scale, d.boat_offset());
            let (eye, target) = departure_framing(player, (x, 16.5));
            assert_eq!((eye.0, eye.2, target.0), (player.0, player.1 - FRAME_BACK, x), "frame {frames}: the eye stays, the view is at the middle");
            assert!(target.0 <= last + 1e-4, "frame {frames}: the ship only goes west");
            if target.0 < last - 1e-4 {
                turned += 1;
            }
            last = target.0;
            frames += 1;
        }
        assert!(frames > 90 && turned > 20 && last < middle - 20., "{frames} frames, turned in {turned}, ended at x {last}");
    }

    /// The eye stands north of the player and above, looks south at the hull, and turns with the ship's middle as it sails west.
    #[test]
    fn the_departure_camera_stands_north_looks_south_and_turns_with_the_ship() {
        let (eye, target) = departure_framing((32., 13.), (30., 16.5));
        assert!(eye.2 < 13. - 8.9 && eye.1 > 5.9, "about 9 north and 6 up: {eye:?}");
        assert!(target.2 > eye.2, "looking south");
        let (_, later) = departure_framing((32., 13.), (22., 16.5));
        assert!(later.0 < target.0, "the view turns west with the ship");
    }
}

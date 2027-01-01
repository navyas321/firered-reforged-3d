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
    crate::world_effects::Placed { name: SMOKE_EFFECT.to_owned(), at: funnel, turn: 0., scale: [1.; 3], part: Default::default(), later: 0., water: None, going: [0.; 3] }
}

/// Let's Go's own water at her side and behind her in that scene.
pub const WAKE_EFFECT: &str = "ev0440_WaterSplash";

/// The demo stands the effect at y 0 and its sea at -0.5 (metres).
pub const WAKE_OVER_SEA: f32 = 0.5;
/// The side shot of her leaving (`ev0440_ship.bseq`): the effect stands still while she slides 3.55 through it; from her middle, toward
/// her bow (cells).
pub const SIDE_SHOT_FIRST: f32 = -8.56;
pub const SIDE_SHOT_LAST: f32 = -5.01;
pub const WAKE_ALONG: f32 = (SIDE_SHOT_FIRST + SIDE_SHOT_LAST) / 2.;

/// The effect's place `along` her hull from her middle (toward her stern counts up), at height `y`.
fn along_her(ship: [f32; 3], turn: f32, along: f32, y: f32, part: crate::world_effects::Part) -> crate::world_effects::Placed {
    let (sin, cos) = turn.sin_cos();
    let at = [ship[0] + along * cos, y, ship[2] - along * sin];
    crate::world_effects::Placed { name: WAKE_EFFECT.to_owned(), at, turn, scale: [1.; 3], part, later: 0., water: None, going: [0.; 3] }
}

/// The water that effect fires and lets die: along her hull and astern of it, turned as she is, over the sea as the demo's lies over its
/// own.
pub fn wake_effect(ship: [f32; 3], turn: f32, sea: f32) -> crate::world_effects::Placed {
    along_her(ship, turn, WAKE_ALONG, sea + WAKE_OVER_SEA, crate::world_effects::Part::Flowing)
}

/// What she throws stays where it was thrown while she goes on: `place` given her own speed in the world, cells a second (a
/// pixel every `BOAT_FRAMES_PER_PIXEL` frames, times `scale`, her length over the picture's), the way her bow points (west at
/// `turn` 0).
pub fn trailing(mut place: crate::world_effects::Placed, turn: f32, scale: f32) -> crate::world_effects::Placed {
    let speed = 60. / BOAT_FRAMES_PER_PIXEL as f32 / TILE as f32 * scale;
    let (sin, cos) = turn.sin_cos();
    place.going = [-cos * speed, 0., sin * speed];
    place
}

/// Her file's rows as they are laid (BUG-5e1a7bb5, design/anne-mist-design-1231.md). The three sheets (`teri_R`, `teri_L`,
/// `teri_Back`) are not: drawn, they read as a flat white net over her plates. The water astern (`water_back`) is the trail,
/// flat on the sea after FireRed's wake. The quay side's rows lie 0.7 further out than the demo's: our plates are that much
/// wider at the sea.
pub fn rows_drawn(emitters: &mut serde_json::Value) {
    let Some(rows) = emitters.as_array_mut() else { return };
    rows.retain(|row| !row["name"].as_str().is_some_and(|n| n.starts_with("teri_")));
    for row in rows.iter_mut() {
        let name = row["name"].as_str().unwrap_or_default().to_owned();
        if ["water_moya", "water_R__Copy1", "water_R__Copy1_Copy1"].contains(&name.as_str()) {
            if let Some(place) = row.get_mut("path").and_then(|p| p.get_mut(0)) {
                place[3] = (-QUAY_SIDE_OUT * 100.).into();
            }
        }
        if name != "water_back" {
            continue;
        }
        // (the effect stands 0.5 over the sea; the trail 0.2, and does not rise)
        if let Some(place) = row.get_mut("path").and_then(|p| p.get_mut(0)) {
            place[2] = ((TRAIL_OVER_SEA - WAKE_OVER_SEA) * 100.).into();
        }
        row["direction"] = serde_json::json!([1, 0, 0]);
        row["draw"] = "flat".into();
        row["fall"] = serde_json::json!([0, 0, 0]);
        row["alpha"] = serde_json::json!([[0, 0], [0.25, WAKE_COVER], [0.6, WAKE_COVER], [1, 0]]);
        row["left_often"] = 10.into();
        if let Some(row) = row.as_object_mut() {
            row.remove("soft");
        }
        if let Some(picture) = row.get_mut("picture").and_then(|p| p.as_object_mut()) {
            picture.remove("second");
            picture.remove("third");
        }
    }
}
/// The cover of the water astern at its fullest.
const WAKE_COVER: f32 = 0.8;
const TRAIL_OVER_SEA: f32 = 0.2;
/// How far out the quay side's rows lie from the effect's middle line (cells; the file's 4.6).
const QUAY_SIDE_OUT: f32 = 5.3;

/// Let's Go's confetti of that scene, the one that goes round without end.
pub const CONFETTI_EFFECT: &str = "ev0440_TickerTape01";
/// Its place in the side shot, at size 1.5: this far astern of her water's place, this far out from her middle line to the quay,
/// this high over the sea (cells).
pub const CONFETTI_ASTERN: f32 = 10.;
pub const CONFETTI_OUT: f32 = 7.75;
pub const CONFETTI_OVER_SEA: f32 = 6.;

/// The confetti by the quay she leaves: `ship` her place at rest, `turn` hers, on the side the player (`player_z`) stands on.
pub fn confetti_effect(ship: [f32; 3], turn: f32, sea: f32, player_z: f32) -> crate::world_effects::Placed {
    let along = (WAKE_ALONG + CONFETTI_ASTERN) * turn.cos();
    let at = [ship[0] + along, sea + CONFETTI_OVER_SEA, ship[2] + (player_z - ship[2]).signum() * CONFETTI_OUT];
    crate::world_effects::Placed { name: CONFETTI_EFFECT.to_owned(), at, turn, scale: [1.5; 3], part: Default::default(), later: 0., water: None, going: [0.; 3] }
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
    /// The boat's slide as an even one, pixels (0 or below): her own place steps a pixel at a time, and what she throws is laid
    /// from this, or the trail shakes by that much.
    pub fn even_offset(&self) -> f32 {
        -(self.running as f32) / BOAT_FRAMES_PER_PIXEL as f32
    }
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

    /// BUG-5e1a7bb5 (second reader 20:49): the sheets along her hull read as a flat white net over bare plates, and Let's Go's
    /// own scene has mist, splashes and confetti there: no sheet is laid.
    #[test]
    fn no_sheet_is_laid_along_her_hull() {
        let made = file_s_rows();
        let wake = wake_effect([41., -1.5, 25.], 0., -0.5);
        let out = crate::world_effects::sprites(&made[WAKE_EFFECT], 4., &wake);
        assert!(!out.is_empty() && out.iter().all(|s| !made[WAKE_EFFECT].files[&s.file][s.emitter].endless));
        let standing = crate::world_effects::Placed { part: crate::world_effects::Part::Standing, ..wake };
        assert!(crate::world_effects::sprites(&made[WAKE_EFFECT], 1., &standing).is_empty(), "her file's three sheets are left out");
    }

    /// What she throws stays on the sea where it was thrown, so that a trail lies astern (FireRed draws one): her own speed,
    /// a pixel every 5 frames times her length over the picture's, the way her bow points (west at turn 0).
    #[test]
    fn her_water_is_left_behind_as_she_sails() {
        let k = 26.04 / 8.;
        let speed = 60. / BOAT_FRAMES_PER_PIXEL as f32 / TILE as f32 * k;
        for (turn, way) in [(0., -1.0_f32), (std::f32::consts::PI, 1.)] {
            let going = trailing(wake_effect([41., -1.5, 25.], turn, -0.5), turn, k).going;
            assert!((going[0] - way * speed).abs() < 1e-3 && going[1] == 0. && going[2].abs() < 1e-3, "{going:?} against {speed}");
        }
    }

    /// Let's Go's endless confetti (TickerTape01; 02 plays only in its last shot, once): 10 astern of her water's place at rest,
    /// 7.75 out from her middle line to the quay the player stands on, 6 over the sea, at size 1.5.
    #[test]
    fn confetti_falls_between_her_and_the_quay() {
        let (ship, sea) = ([41., -1.5, 25.], -0.5);
        for (player_z, side) in [(13., -1.0_f32), (37., 1.)] {
            for (turn, way) in [(0., 1.0_f32), (std::f32::consts::PI, -1.)] {
                let confetti = confetti_effect(ship, turn, sea, player_z);
                assert_eq!((confetti.name.as_str(), confetti.going, confetti.scale, confetti.later), ("ev0440_TickerTape01", [0.; 3], [1.5; 3], 0.));
                let want = [41. + way * 3.215, sea + 6., 25. + side * 7.75];
                assert!(confetti.at.iter().zip(want).all(|(a, b)| (a - b).abs() < 1e-3), "{:?} {want:?}", confetti.at);
            }
        }
    }

    /// She smokes with Let's Go's own effect of her leaving scene, at her funnel: no ball of ours.
    #[test]
    fn she_smokes_with_let_s_go_s_effect_at_her_funnel() {
        let smoke = smoke_effect([3., 8., 25.]);
        assert_eq!((smoke.name.as_str(), smoke.at, smoke.turn, smoke.scale), ("ev0440_ShipSmoke", [3., 8., 25.], 0., [1.; 3]));
    }

    /// Where a part of the effect comes out, `at` metres from the effect's own place.
    fn made_at(place: &crate::world_effects::Placed, [x, y, z]: [f32; 3]) -> [f32; 3] {
        let (s, c) = place.turn.sin_cos();
        let [x, y, z] = [x * place.scale[0], y * place.scale[1], z * place.scale[2]];
        [place.at[0] + x * c + z * s, place.at[1] + y, place.at[2] + z * c - x * s]
    }

    /// Her wake is Let's Go's own effect of her leaving scene: over the sea as the demo's lies over its own (BUG-5e1a7bb5), at the middle
    /// of the side shot (her stern at its +x end, 13 cells from her middle, half 4.24 wide), as she stands and turned half round.
    #[test]
    fn her_wake_is_let_s_go_s_effect_along_her_hull_on_the_sea() {
        let (ship, sea) = ([41., -1.5, 25.], -0.5);
        for (turn, way) in [(0., 1.0_f32), (std::f32::consts::PI, -1.)] {
            let wake = wake_effect(ship, turn, sea);
            assert_eq!((wake.name.as_str(), wake.turn, wake.part), ("ev0440_WaterSplash", turn, crate::world_effects::Part::Flowing));
            assert!((wake.at[1] - (sea + 0.5)).abs() < 1e-4, "{:?}", wake.at);
            // The file's own places: the wave ring, the water behind her and the splash at her side.
            let ring = made_at(&wake, [10., -0.4, 0.]);
            assert!((ring[1] - (sea + 0.1)).abs() < 0.01, "the ring 0.1 over the sea: {ring:?}");
            let back = made_at(&wake, [21., -0.9, 0.]);
            assert!((back[1] - (sea - 0.4)).abs() < 0.01, "the water behind her 0.4 under it: {back:?}");
            let astern = (back[0] - ship[0]) * way - 13.;
            assert!((1.0..=2.5).contains(&astern), "astern of her stern's end: {astern}");
            let splash = made_at(&wake, [11., -0.6, -4.6]);
            assert!((splash[2] - ship[2]).abs() > 4.24, "her splash outside her hull: {splash:?}");
        }
        assert!((-8.56..=-5.01).contains(&WAKE_ALONG), "within the side shot: {WAKE_ALONG}");
        assert!((WAKE_ALONG - (-8.56 - 5.01) / 2.).abs() < 1e-4, "at its middle: {WAKE_ALONG}");
    }

    /// Her two side sheets and the water astern of her as the file says them (`ev0440_WaterSplash`).
    fn file_s_rows() -> std::collections::HashMap<String, crate::made_move::Made> {
        let picture = r#"{"file":"pictures/p.png","across":1,"down":1,"frames":1}"#;
        let sheet = |name: &str, z: i32, lean: f32| format!(r#"{{"name":"{name}","delay":0,"duration":1,"count":1,"every":30,"life":100,"size":[2100,500,200],"follows":true,"draw":"own","rotation":3.1416,"path":[[0,1050,-60,{z}]],"tilt":[{lean},0,0],"plane":[{lean},0,0],"endless":true,"picture":{picture}}}"#);
        // (the maker's own rows, their pictures one stand-in)
        let water = r#"{"name":"water_back","delay":0,"duration":30,"count":8.0,"every":30,"life":200,"life_random":0.5,"size":[200.0,200.0,200.0],"size_random":[0.2,0.2,0.2],"speed":0.0,"push":3.0,"direction":[1.0,0.3,0.0],"radius":[65.0,50.0,20.0],"position_random":30.0,"follows":true,"fall":[0.0,-0.02,0.0],"blend":"over","bright":1.4,"shape":"line_z","arc":1.0472,"arc_from":-0.5236,"line":[700.0,0.0],"line_parts":8,"line_every":8.0,"turn_random":6.2832,"colour":[[0.03,0.8254,0.8753,1.0],[0.39,0.7222,0.9206,1.0]],"alpha":[[0.0,0.0],[0.5,0.2381],[1.0,0.0]],"alpha_2":[[0.0,1.0]],"grow":[[0.0,0.96,0.96,0.96],[0.2,1.16,1.16,1.16],[0.44,1.3,1.3,1.3],[0.71,1.41,1.41,1.41],[1.0,1.47,1.47,1.47]],"colour_2":[[0.0,0.7381,0.9002,1.0]],"combine":"mix","mix":true,"fall_whole":true,"path":[[0,2100.0,-90.0,0.0]],"loop":true,"soft":1.0,"picture":{"file":"pictures/p.png","across":1,"down":1,"frames":1}}"#;
        let splashes = r#"{"name":"water_R__Copy1","delay":0,"duration":10,"count":8.0,"every":10,"life":100,"life_random":0.3,"size":[200.0,200.0,200.0],"size_random":[0.6,0.6,0.6],"speed":0.0,"push":2.0,"direction":[1.0,0.3,-0.2],"radius":[65.0,50.0,20.0],"position_random":30.0,"follows":true,"fall":[0.0,-0.02,0.0],"blend":"over","bright":1.4,"shape":"line_z","arc":1.0472,"arc_from":-0.5236,"line":[1500.0,0.0],"line_parts":8,"line_every":8.0,"turn_random":6.2832,"colour":[[0.03,0.8254,0.8753,1.0],[0.39,0.8175,0.9478,1.0]],"alpha":[[0.0,0.46],[0.11,1.0],[0.29,0.3455],[0.66,0.0],[1.0,0.0]],"alpha_2":[[0.0,1.0]],"grow":[[0.0,0.96,0.96,0.96],[0.2,1.16,1.16,1.16],[0.44,1.3,1.3,1.3],[0.71,1.41,1.41,1.41],[1.0,1.47,1.47,1.47]],"colour_2":[[0.0,0.6825,0.8791,1.0]],"combine":"mix","mix":true,"fall_whole":true,"path":[[0,1100.0,-60.0,-460.0]],"tilt":[0.0,1.5708,0.0],"loop":true,"soft":1.0,"picture":{"file":"pictures/p.png","across":1,"down":1,"frames":1}}"#;
        crate::world_effects::parse(&format!(r#"{{"effects":{{"{WAKE_EFFECT}":{{"emitters":[{},{},{water},{splashes}]}}}}}}"#, sheet("teri_R", -380, -0.6109), sheet("teri_L", 380, 0.6109)))
    }

    /// Her water as she sails: its place at her middle, left behind at her speed by her model's length.
    fn sailing(ship: [f32; 3], sea: f32) -> crate::world_effects::Placed {
        trailing(wake_effect(ship, 0., sea), 0., 26.04 / 8.)
    }

    /// BUG-5e1a7bb5 (design/anne-mist-design-1231.md, rule 5): her trail lies ON the sea, as FireRed's wake does: from 2 to 8
    /// cells astern and 4.5 to either side white covers a quarter to a half of it, from 2 s after she starts.
    #[test]
    fn her_trail_lies_on_the_sea() {
        let (ship, sea) = ([41., -1.5, 25.], -0.5);
        let made = file_s_rows();
        let place = sailing(ship, sea);
        for secs in [3., 6., 10.] {
            let (mut cover, mut seen) = (0., 0);
            for s in crate::world_effects::sprites(&made[WAKE_EFFECT], secs, &place) {
                let e = &made[WAKE_EFFECT].files[&s.file][s.emitter];
                if e.life != 200. {   // her trail: the one part that lives 200 frames
                    continue;
                }
                assert!(e.draw == "flat" && e.soft.is_none(), "{} {:?}", e.draw, e.soft);
                assert!((0.05..=0.35).contains(&(s.pos[1] - sea)), "at {secs}: {} over the sea", s.pos[1] - sea);
                let astern = s.pos[0] - (ship[0] + 13.);
                if (2. ..8.).contains(&astern) && (s.pos[2] - ship[2]).abs() <= 4.5 {
                    cover += s.rgba[3] * s.size[0] * s.size[0] * 0.028;
                    seen += 1;
                }
            }
            assert!((0.25..=0.5).contains(&(cover / 54.)), "at {secs} s: {} of the sea by {seen} cards", cover / 54.);
        }
    }

    /// Her splashes fire as often as their file says (ten times that was the SEAGALLOP's, at 34 cells a second): about 70 alive,
    /// none inside her plates.
    #[test]
    fn her_splashes_keep_the_file_s_rate() {
        let (ship, sea) = ([41., -1.5, 25.], -0.5);
        let made = file_s_rows();
        let splashes: Vec<_> = crate::world_effects::sprites(&made[WAKE_EFFECT], 6., &sailing(ship, sea)).into_iter()
            .filter(|s| made[WAKE_EFFECT].files[&s.file][s.emitter].every == 10.).collect();   // her splashes: the one part born every 10 frames
        assert!((50..=90).contains(&splashes.len()), "{}", splashes.len());
        assert!(splashes.iter().all(|s| (s.pos[2] - ship[2]).abs() >= 4.9), "{:?}", splashes.iter().map(|s| s.pos[2] - ship[2]).fold(9., f32::min));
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

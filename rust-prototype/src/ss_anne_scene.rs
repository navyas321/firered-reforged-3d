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
/// The demo's ship has its own place 0.5 over its keel, and the effect at that height.
pub const SHEEN_OVER_KEEL: f32 = 0.5;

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

/// What of that effect stands for good (the sheets): it dresses her hull, so it goes with her keel (`ship[1]`), not the sea. In the demo
/// the two heights are one; in our harbour she lies deeper. A reading. It is placed where the file first stands it against her, the side
/// shot's first frame, not at the middle of a shot she slides through: there its sheets end at her stern (BUG-5e1a7bb5).
pub fn sheen_effect(ship: [f32; 3], turn: f32) -> crate::world_effects::Placed {
    along_her(ship, turn, SIDE_SHOT_FIRST, ship[1] + SHEEN_OVER_KEEL, crate::world_effects::Part::Standing)
}

/// Where the side sheets are laid from and to, from her middle toward her stern (cells): from where her side turns in to the bow (her
/// model's half width is full from 5 ahead of her middle) to where the file ends them, at her stern.
const FOAM_FROM: f32 = -5.;
const FOAM_TO: f32 = SIDE_SHOT_FIRST + 21.;
/// How far out of her centre line their middle stands (hundredths): leaning out, they then meet the sea at her plates, 3.9.
const FOAM_OUT: f32 = 310.;

/// The leaving ship's standing sheets as they are drawn, stepped off her file (BUG-5e1a7bb5, D-2294, a reading): the two along her hull
/// (`teri_R`, `teri_L`) without the mask their program multiplies in, so they are the low white foam on her waterline, and the one across
/// her stern (`teri_Back`), which stood there as a net, not laid at all. As the file says them, 21 long and 3.8 out, they ran on past
/// her bow over open water and the rocks. The water astern (`water_back`), 0.4 under the sea at a quarter of its cover, is laid on the
/// sea and seen: FireRed draws a wake behind her.
pub fn sheets_drawn(emitters: &mut serde_json::Value) {
    let Some(rows) = emitters.as_array_mut() else { return };
    rows.retain(|row| row["name"] != "teri_Back");
    for row in rows.iter_mut().filter(|row| row["name"] == "teri_R" || row["name"] == "teri_L") {
        // (the third place is the third picture's lie)
        if row["picture"].as_object_mut().and_then(|p| p.remove("third")).is_some() {
            if let Some(places) = row["places"].as_array_mut() {
                places.truncate(2);
            }
        }
        if let Some(size) = row.get_mut("size") {
            size[0] = ((FOAM_TO - FOAM_FROM) * 100.).into();
        }
        if let Some(place) = row.get_mut("path").and_then(|p| p.get_mut(0)) {
            let side = place[3].as_f64().unwrap_or(0.).signum() as f32;
            place[1] = (((FOAM_FROM + FOAM_TO) / 2. - SIDE_SHOT_FIRST) * 100.).into();
            place[3] = (side * FOAM_OUT).into();
        }
    }
    for row in rows.iter_mut().filter(|row| row["name"] == "water_back") {
        // (the effect stands 0.5 over the sea; it does not sink)
        if let Some(place) = row.get_mut("path").and_then(|p| p.get_mut(0)) {
            place[2] = (-WAKE_OVER_SEA * 100.).into();
        }
        row["fall"] = serde_json::json!([0, 0, 0]);
        row["alpha"] = serde_json::json!([[0, 0], [0.25, WAKE_COVER], [0.6, WAKE_COVER], [1, 0]]);
    }
}
/// The cover of the water astern at its fullest.
const WAKE_COVER: f32 = 0.8;

/// Where a side sheet's foam stands over the sea, out of her centre line (cells): from where it meets the water to its top edge.
const FOAM_BAND: [f32; 2] = [3.87, 4.53];

/// Her side sheets as they are drawn beside rocks (BUG-5e1a7bb5, D-2334): where a rock's cell stands under a sheet there is no waterline
/// for foam to lie on, so that cell's length of that side is left out. One placement for each stretch of each side that is kept, its
/// cards held to it; with no rock under either sheet, the sheet itself, whole. She lies along the cells' rows (turned none or half round).
pub fn sheets_held(sheen: crate::world_effects::Placed, rocks: &[crate::Cell]) -> Vec<crate::world_effects::Placed> {
    const FAR: f32 = 100_000.;
    let (way, z) = (sheen.turn.cos().signum(), sheen.at[2]);
    let ends = [FOAM_FROM, FOAM_TO].map(|v| sheen.at[0] + way * (v - SIDE_SHOT_FIRST));
    let (first, last) = (ends[0].min(ends[1]), ends[0].max(ends[1]));
    // (a cell's square is half a cell to each side of where the game has it)
    let under = [-1.0_f32, 1.].map(|side| {
        let (near, far) = (z + side * FOAM_BAND[0], z + side * FOAM_BAND[1]);
        let (low, high) = (near.min(far), near.max(far));
        let mut columns: Vec<i32> = rocks.iter().filter(|c| (c.1 as f32 + 0.5) > low && (c.1 as f32 - 0.5) < high).map(|c| c.0).collect();
        columns.sort_unstable();
        columns.dedup();
        columns
    });
    if !under.iter().flatten().any(|c| (*c as f32 + 0.5) > first && (*c as f32 - 0.5) < last) {
        return vec![sheen];
    }
    let mut out = Vec::new();
    for (columns, across) in under.iter().zip([[-FAR, z], [z, FAR]]) {
        let mut from = -FAR;
        for (start, end) in columns.iter().map(|c| (*c as f32 - 0.5, *c as f32 + 0.5)).chain([(FAR, FAR)]) {
            if start > from && start > first && from < last {
                let water = Some([[from, start, 0., 0.], [across[0], 0., across[1], 0.], [0., 0., 1., 1.]]);
                out.push(crate::world_effects::Placed { water, ..sheen.clone() });
            }
            from = end;
        }
    }
    out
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

    /// Her hull's two sheets are laid unmasked on her keel's height, and the stern's is not laid (BUG-5e1a7bb5, D-2294).
    #[test]
    fn the_leaving_ship_lays_her_hull_s_foam_unmasked_and_no_sheet_across_her_stern() {
        let one = r#"{"file":"pictures/p.png","across":1,"down":1,"frames":1,"second":{"file":"pictures/q.png","across":1,"down":1,"frames":1},"third":{"file":"pictures/m.png","across":1,"down":1,"frames":1}}"#;
        let row = |name: &str| format!(r#"{{"name":"{name}","delay":0,"duration":1,"count":1,"every":30,"life":100,"size":[880,500,200],"draw":"own","endless":true,"places":[{{"slide":[0.01,0]}},{{"slide":[0,0.01]}},{{"turn":[0,3.1416,0]}}],"picture":{one}}}"#);
        let made = crate::world_effects::parse(&format!(r#"{{"effects":{{"{WAKE_EFFECT}":{{"emitters":[{},{},{}]}}}}}}"#, row("teri_R"), row("teri_Back"), row("teri_L")));
        let ship = [41., -1.5, 25.];
        let sheen = sheen_effect(ship, 0.);
        assert!((sheen.at[1] - (ship[1] + 0.5)).abs() < 1e-4, "{}", sheen.at[1]);
        let out = crate::world_effects::sprites(&made[WAKE_EFFECT], 0.1, &sheen);
        assert_eq!(out.len(), 2, "her two sides, not the stern's");
        for card in &out {
            let (_, turns) = card.apart.expect("its two pictures");
            assert_eq!(turns[2], 0., "no mask");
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
        let water = format!(r#"{{"name":"water_back","delay":0,"duration":30,"count":1,"every":30,"life":200,"size":[200,200,200],"push":3,"direction":[1,0.3,0],"radius":[65,50,20],"position_random":30,"follows":true,"fall":[0,-0.02,0],"blend":"over","bright":1.4,"shape":"line_z","line":[700,0],"line_parts":8,"alpha":[[0,0],[0.5,0.2381],[1,0]],"path":[[0,2100,-90,0]],"loop":true,"picture":{picture}}}"#);
        crate::world_effects::parse(&format!(r#"{{"effects":{{"{WAKE_EFFECT}":{{"emitters":[{},{},{water}]}}}}}}"#, sheet("teri_R", -380, -0.6109), sheet("teri_L", 380, 0.6109)))
    }

    /// BUG-5e1a7bb5: her side turns in to the bow 5 ahead of her middle (her model's half width, 4.0 there and 2.5 at the old end), and
    /// the foam ends there, meeting the sea at her plates, not out over open water and the rocks beside her.
    #[test]
    fn the_foam_ends_where_her_side_turns_in_and_lies_at_her_plates() {
        let ship = [41., -1.5, 25.];
        let sheen = sheen_effect(ship, 0.);
        let cards = crate::world_effects::sprites(&file_s_rows()[WAKE_EFFECT], 1., &sheen);
        assert_eq!(cards.len(), 2);
        for card in &cards {
            let (bow, stern) = (card.pos[0] - card.size[0] / 2. - ship[0], card.pos[0] + card.size[0] / 2. - ship[0]);
            assert!((bow - (-5.)).abs() < 0.05 && (stern - 12.44).abs() < 0.05, "from {bow} to {stern}");
            // (leaning 0.6109 out, its middle 1.1 under the sea)
            let meets = (card.pos[2] - ship[2]).abs() + 0.6109_f32.tan() * (-0.5 - card.pos[1]);
            assert!((3.8..=4.0).contains(&meets), "meets the sea {meets} out");
        }
    }

    /// Whether her foam is drawn at a point of the ground: by one of the placements, whose box, if it has one, holds the point.
    fn foam_at(drawn: &[crate::world_effects::Placed], x: f32, z: f32) -> usize {
        drawn.iter().filter(|p| p.water.is_none_or(|[along, across, up]| up[2] == 1. && up[3] == 1. && x >= along[0] && x < along[1] && z >= across[0] && z < across[2])).count()
    }

    /// BUG-5e1a7bb5, D-2334: where a rock's cell stands under one of her side sheets there is no waterline for foam to lie on: that
    /// length of that side is left out, a cell at a time, and no other.
    #[test]
    fn her_foam_is_left_out_where_a_rock_s_cell_stands_under_the_sheet() {
        // As the harbour has her: her centre line at z 24.5665, so a sheet's foot and top lie 3.87 and 4.53 out, over rows 20 and 21
        // of the one side and 28 and 29 of the other. She lies with her middle at x 30, her sheets from 25 to 42.44.
        let ship = [30., -1.5, 24.5665];
        for turn in [0., std::f32::consts::PI] {
            let way: f32 = if turn == 0. { 1. } else { -1. };
            let sheen = sheen_effect(ship, turn);
            // Rocks: a run of two and one alone under the south side, one under the north; one far off her side, one past her ends.
            let at = |x: f32| (30. + way * (x - 30.)).round() as i32;
            let rocks = [(at(28.), 20), (at(29.), 21), (at(35.), 21), (at(38.), 29), (at(32.), 18), (at(60.), 20)].map(|(x, z)| crate::Cell(x, z));
            let drawn = sheets_held(sheen.clone(), &rocks);
            for step in 0..=170 {
                let x = 30. + way * (-4.9 + step as f32 * 0.1);
                // (a cell's own square, half a cell to each side of its number)
                let under = |rows: [i32; 2]| rocks.iter().any(|r| rows.contains(&r.1) && (x - r.0 as f32).abs() < 0.5);
                if rocks.iter().any(|r| ((x - r.0 as f32).abs() - 0.5).abs() < 0.02) {
                    continue;
                }
                for z in [ship[2] - 4.5, ship[2] - 3.9] {
                    assert_eq!(foam_at(&drawn, x, z), usize::from(!under([20, 21])), "south at {x}, turned {turn}");
                }
                assert_eq!(foam_at(&drawn, x, ship[2] + 4.2), usize::from(!under([28, 29])), "north at {x}, turned {turn}");
            }
            assert!(drawn.iter().all(|p| (&p.name, p.at, p.turn, p.part) == (&sheen.name, sheen.at, sheen.turn, sheen.part)), "the same sheet, held");
        }
        // With no rock under either sheet she is drawn as she was, whole.
        let sheen = sheen_effect(ship, 0.);
        for clear in [vec![], vec![crate::Cell(30, 18), crate::Cell(60, 20), crate::Cell(10, 21)]] {
            assert_eq!(sheets_held(sheen.clone(), &clear), [sheen.clone()]);
        }
    }

    /// BUG-5e1a7bb5: FireRed draws a wake behind her as she leaves; the file's water astern lies 0.4 under the sea at a quarter of its
    /// cover and was never seen.
    #[test]
    fn a_wake_astern_of_her_is_seen_from_the_quay() {
        let (ship, sea) = ([41., -1.5, 25.], -0.5);
        let wake = wake_effect(ship, 0., sea);
        let made = file_s_rows();
        for secs in [4., 6., 9.] {
            let seen: Vec<(f32, f32)> = crate::world_effects::sprites(&made[WAKE_EFFECT], secs, &wake).iter()
                .filter(|s| s.pos[0] - ship[0] > 13.).map(|s| (s.pos[1] - sea, s.rgba[3])).collect();
            assert!(seen.iter().filter(|(over, cover)| *over >= -0.2 && *cover >= 0.35).count() >= 2, "at {secs} s (over the sea, cover): {seen:?}");
        }
    }

    /// The sheets stand against her plates: the card 5 high, leaning 0.6109 out, its place (12.28, -0.6, -3.1) from the effect's.
    #[test]
    fn her_sheets_stand_against_her_plates_no_higher_than_her_round_windows() {
        let (ship, sea) = ([41., -1.5, 25.], -0.5);
        let sheen = sheen_effect(ship, 0.);
        assert_eq!(sheen.part, crate::world_effects::Part::Standing);
        let (lean, card) = (0.6109_f32, 5.0_f32);
        let place = made_at(&sheen, [(FOAM_FROM + FOAM_TO) / 2. - SIDE_SHOT_FIRST, -0.6, -FOAM_OUT / 100.]);
        let top = place[1] + card / 2. * lean.cos();
        assert!((top - (sea + 0.95)).abs() < 0.01, "its top edge: {top}");
        assert!(top < ship[1] + 1.94 + 0.05, "under the round windows' rim: {top}");
        let crosses = FOAM_OUT / 100. + lean.tan() * (sea - place[1]).abs();
        assert!((crosses - 3.87).abs() < 0.01, "at her plates at the sea line: {crosses}");
        let forward = sheen.at[0] - ship[0];
        assert!((forward - (-8.56)).abs() < 1e-3, "the effect's place: {forward}");
    }

    /// The sheets are placed where the file first stands them against her (the side shot's first frame), so that none stands in open
    /// water behind her (BUG-5e1a7bb5): her stern's end is 13 cells from her middle (13.02 her model's), the sea line at 12.5.
    #[test]
    fn her_sheets_end_at_her_stern_and_none_stands_in_open_water_behind_her() {
        let (ship, sea) = ([41., -1.5, 25.], -0.5);
        for (turn, way) in [(0., 1.0_f32), (std::f32::consts::PI, -1.)] {
            let sheen = sheen_effect(ship, turn);
            let along = (sheen.at[0] - ship[0]) * way;
            assert!((along - (-8.56)).abs() < 1e-3, "the side shot's first frame: {along}");
            assert!((FOAM_TO - 12.44).abs() < 0.01 && FOAM_TO <= 12.5, "the side sheets end at her stern: {FOAM_TO}");
            // The stern's sheet: its place 21.2 of the effect's, 1.1 under the sea, leaning 0.6632 astern, 5 high.
            let (lean, card) = (0.6632_f32, 5.0_f32);
            let place = made_at(&sheen, [21.2, -0.6, 0.]);
            let out = (place[0] - ship[0]) * way;
            assert!((out - 12.64).abs() < 0.01, "at her stern's plates: {out}");
            let crosses = out + lean.tan() * (sea - place[1]);
            assert!((crosses - 13.50).abs() < 0.02 && (crosses - 13.02).abs() < 0.6, "crosses the sea close behind her: {crosses}");
            let top = place[1] + card / 2. * lean.cos();
            assert!((top - (sea + 0.87)).abs() < 0.01, "its top edge: {top}");
            let wake = wake_effect(ship, turn, sea);
            assert!(((wake.at[0] - ship[0]) * way - (-6.785)).abs() < 1e-3, "what flows keeps the shot's middle: {:?}", wake.at);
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

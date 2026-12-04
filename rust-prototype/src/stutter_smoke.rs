//! `--stutter-smoke` (the owner's report of 2026-12-04: "a small stutter when changing areas"), hidden and silent: the player's
//! own movement (free movement, the third-person camera, real key events held down) walks a fixed route over the borders of
//! Pallet Town, Route 1, Viridian City and Route 2, and through two doors in and out (the Viridian Center, the gate of the Viridian
//! Forest), and the time of EVERY frame is written to `stutter-frames.csv` next to the result. A border or a door is a
//! "crossing" the moment the player's map changes; the result names, for each crossing, the slowest frame from a quarter of a second
//! before it to one and a half seconds after it.
//! The rule (WORLD-seamless-areas.md test 2, SW-3): over every crossing the slowest frame is within 4 ms of the average. The average
//! is that of every frame that is not within three seconds of a teleport the script itself makes to reach the next stretch.
//! A frame drawn under the full darkness of a door's fade (fade.rs: the place is built while the screen is black) is not a hitch
//! the player sees: it is left out of the crossing's slowest frame, and written as `slowest_hidden_ms`, so what the fade hides is
//! still told. The scene roots made in each frame, by what made them, are in the frame log and in each crossing's slowest frame.
//! The run passes when the whole route was walked and every crossing meets the rule. Run it only through `tools/run-smoke.ps1`
//! (hidden, no vsync, 240 frames a second at most): the frame times then show the game's own work and not the screen's.
//! Result `stutter-smoke-result.json`, frames `stutter-frames.csv`, pictures `stutter-*.png`; exit 1 on failure.
use super::{Preferences, Simulation, persistence};
use bevy::prelude::*;
use bevy::render::view::screenshot::{Screenshot, save_to_disk};
use firered_native_prototype::Cell;
use firered_native_prototype::core::Play;
use std::path::PathBuf;
use std::time::Instant;

/// A crossing's slowest frame may be this much above the average frame (milliseconds): the design's rule.
const ALLOWED_MS: f32 = 4.;
/// The frames looked at around a crossing, in seconds: a little before it and long enough after it for work spread over frames.
const BEFORE_S: f32 = 0.25;
const AFTER_S: f32 = 1.5;
/// After a teleport of the script, or a picture, the frames are left out of the average for this long (milliseconds).
const SETTLE_MS: u128 = 3000;
/// A walk that has not reached its map after this many seconds has failed.
const LIMIT_S: f32 = 30.;

/// One thing the script does.
#[derive(Clone, Debug)]
enum Step {
    /// Nothing, for this many milliseconds (the game loads).
    Wait(u32),
    /// A Story game on Pallet Town.
    Setup,
    /// Teleport to a place and let the map's pieces settle: the frames of the next three seconds are not counted.
    Place(&'static str, i32, i32, Cell),
    /// Hold this arrow until the player is on `to` (a crossing), then on for `then_ms` more.
    Cross { label: &'static str, key: KeyCode, to: &'static str, then_ms: u32 },
    Shot(&'static str),
}

struct Frame {
    t: f32,
    ms: f32,
    /// Where the frame went: the game's own systems (the start of the frame to the start of PostUpdate, with the commands they
    /// queued applied), the rest of the main world's schedule (PostUpdate to Last), and what is left (extract, the render and
    /// the present: the screen's side).
    update_ms: f32,
    post_ms: f32,
    /// `rebuild` and the commands it queued, applied; and the Let's Go scenes made in the SpawnScene schedule.
    rebuild_ms: f32,
    scene_ms: f32,
    map: u16,
    counted: bool,
    /// The screen was fully dark (a door's fade) at the end of the frame: nobody sees how long it took.
    dark: bool,
    /// The glTF scene roots made this frame, by source (`Roots`).
    roots: Roots,
}

/// The scene roots made in one frame (each is instantiated by the scene spawner): the Let's Go area scenes, the border fill's
/// trees, the pieces of a map (fences, signs, doors, grass), the pieces of no map (tag 0), people and other models.
#[derive(Clone, Copy, Default, Debug)]
pub(super) struct Roots {
    scenes: u16,
    trees: u16,
    pieces: u16,
    loose: u16,
    people: u16,
    other: u16,
}

struct Crossing {
    label: &'static str,
    row: usize,
    t: f32,
    from: String,
    to: String,
}

#[derive(Resource, Default)]
pub(super) struct StutterSmoke {
    result: Option<PathBuf>,
    script: Vec<Step>,
    at: usize,
    step_from: Option<Instant>,
    arrived: Option<Instant>,
    started: Option<Instant>,
    last_frame: Option<Instant>,
    post_at: Option<Instant>,
    last_at: Option<Instant>,
    rebuild_from: Option<Instant>,
    rebuild_to: Option<Instant>,
    scene_from: Option<Instant>,
    scene_to: Option<Instant>,
    settle_until: Option<Instant>,
    /// Set at the end of each frame: the screen is fully dark, and the scene roots made in it.
    dark_last: bool,
    roots_now: Roots,
    live: bool,
    maps: Vec<String>,
    frames: Vec<Frame>,
    crossings: Vec<Crossing>,
    prev_map: String,
    checks: Vec<serde_json::Value>,
    shots: Vec<String>,
    done: bool,
}

impl StutterSmoke {
    pub fn new(enabled: bool, result: PathBuf) -> Self {
        let mut s = vec![Step::Wait(4000), Step::Setup];
        // Pallet Town <-> Route 1, three times: the first crossing makes Route 1's pieces, the next ones should make nothing.
        s.push(Step::Place("pallet", 12, 6, Cell(0, -1)));
        for n in 1..=3 {
            s.push(Step::Cross { label: ["pallet->route1 #1", "pallet->route1 #2", "pallet->route1 #3"][n - 1], key: KeyCode::ArrowUp, to: "route1", then_ms: 1500 });
            s.push(Step::Cross { label: ["route1->pallet #1", "route1->pallet #2", "route1->pallet #3"][n - 1], key: KeyCode::ArrowDown, to: "pallet", then_ms: 1500 });
        }
        // Route 1 <-> Viridian City, twice (back on Route 1 he stops above its ledge, which only a step down can pass).
        s.push(Step::Place("route1", 12, 4, Cell(0, -1)));
        s.push(Step::Cross { label: "route1->viridian #1", key: KeyCode::ArrowUp, to: "viridian", then_ms: 1500 });
        s.push(Step::Shot("stutter-01-viridian"));
        s.push(Step::Cross { label: "viridian->route1 #1", key: KeyCode::ArrowDown, to: "route1", then_ms: 300 });
        s.push(Step::Cross { label: "route1->viridian #2", key: KeyCode::ArrowUp, to: "viridian", then_ms: 1500 });
        s.push(Step::Cross { label: "viridian->route1 #2", key: KeyCode::ArrowDown, to: "route1", then_ms: 300 });
        // Viridian City <-> Route 2, twice.
        s.push(Step::Place("viridian", 21, 4, Cell(0, -1)));
        s.push(Step::Cross { label: "viridian->route2 #1", key: KeyCode::ArrowUp, to: "route2", then_ms: 1500 });
        s.push(Step::Shot("stutter-02-route2"));
        s.push(Step::Cross { label: "route2->viridian #1", key: KeyCode::ArrowDown, to: "viridian", then_ms: 1500 });
        s.push(Step::Cross { label: "viridian->route2 #2", key: KeyCode::ArrowUp, to: "route2", then_ms: 1500 });
        s.push(Step::Cross { label: "route2->viridian #2", key: KeyCode::ArrowDown, to: "viridian", then_ms: 1500 });
        // A door in and out: the Viridian Center.
        s.push(Step::Place("viridian", 26, 29, Cell(0, -1)));
        s.push(Step::Cross { label: "door in: viridian->center", key: KeyCode::ArrowUp, to: "viridian_center", then_ms: 0 });
        s.push(Step::Wait(2500));
        s.push(Step::Shot("stutter-03-center"));
        s.push(Step::Cross { label: "door out: center->viridian", key: KeyCode::ArrowDown, to: "viridian", then_ms: 1500 });
        // A door in and out: Route 2 into the gate of the Viridian Forest.
        s.push(Step::Place("route2", 6, 54, Cell(0, -1)));
        s.push(Step::Cross { label: "door in: route2->forest gate", key: KeyCode::ArrowUp, to: "route2_gate_south", then_ms: 0 });
        s.push(Step::Wait(2500));
        s.push(Step::Cross { label: "door out: forest gate->route2", key: KeyCode::ArrowDown, to: "route2", then_ms: 1500 });
        s.push(Step::Wait(500));
        Self { result: enabled.then_some(result), script: s, ..default() }
    }
    fn check(&mut self, name: &str, ok: bool, detail: String) {
        if !ok {
            eprintln!("[stutter-smoke] FAIL {name}: {detail}");
        }
        self.checks.push(serde_json::json!({ "check": name, "passed": ok, "detail": detail }));
    }
    fn next(&mut self) {
        self.at += 1;
        self.step_from = None;
        self.arrived = None;
    }
    fn map_index(&mut self, name: &str) -> u16 {
        if let Some(i) = self.maps.iter().position(|m| m == name) {
            return i as u16;
        }
        self.maps.push(name.to_string());
        (self.maps.len() - 1) as u16
    }
}

/// The frame the average is taken over and the crossings' windows: written out as the result.
struct Summary {
    average_ms: f32,
    counted: usize,
    median_ms: f32,
    p99_ms: f32,
    slowest_ms: f32,
    crossings: Vec<serde_json::Value>,
    all_met: bool,
    spikes: Vec<serde_json::Value>,
}

fn summarize(sm: &StutterSmoke) -> Summary {
    let counted: Vec<&Frame> = sm.frames.iter().filter(|f| f.counted).collect();
    let n = counted.len().max(1);
    let average_ms = counted.iter().map(|f| f.ms).sum::<f32>() / n as f32;
    let mut sorted: Vec<f32> = counted.iter().map(|f| f.ms).collect();
    sorted.sort_by(|a, b| a.total_cmp(b));
    let at = |q: f32| sorted.get(((sorted.len() as f32 * q) as usize).min(sorted.len().saturating_sub(1))).copied().unwrap_or(0.);
    let limit = average_ms + ALLOWED_MS;
    let mut all_met = true;
    let mut crossings = Vec::new();
    for c in &sm.crossings {
        let all: Vec<&Frame> = sm.frames.iter().filter(|f| f.t >= c.t - BEFORE_S && f.t <= c.t + AFTER_S).collect();
        let hidden = all.iter().filter(|f| f.dark).map(|f| f.ms).fold(0f32, f32::max);
        let window: Vec<&Frame> = all.into_iter().filter(|f| !f.dark).collect();
        let worst = window.iter().max_by(|a, b| a.ms.total_cmp(&b.ms));
        let (max_ms, at_ms) = worst.map_or((0., 0.), |f| (f.ms, (f.t - c.t) * 1000.));
        let over = window.iter().filter(|f| f.ms > limit).count();
        let met = max_ms <= limit;
        all_met &= met;
        crossings.push(serde_json::json!({ "label": c.label, "from": c.from, "to": c.to, "t_s": c.t, "frames": window.len(),
            "slowest_ms": max_ms, "slowest_update_ms": worst.map_or(0., |f| f.update_ms), "slowest_post_ms": worst.map_or(0., |f| f.post_ms),
            "slowest_rebuild_ms": worst.map_or(0., |f| f.rebuild_ms), "slowest_scene_ms": worst.map_or(0., |f| f.scene_ms),
            "slowest_hidden_ms": hidden, "slowest_roots": worst.map_or(String::new(), |f| format!("{:?}", f.roots)),
            "roots_in_window": window.iter().map(|f| u32::from(f.roots.scenes + f.roots.trees + f.roots.pieces + f.roots.loose + f.roots.people + f.roots.other)).sum::<u32>(),
            "slowest_at_ms_from_crossing": at_ms, "frames_over_limit": over, "within_rule": met, "frame": c.row }));
    }
    let mut spikes: Vec<serde_json::Value> = counted.iter().filter(|f| f.ms > limit).map(|f| {
        let near = sm.crossings.iter().find(|c| f.t >= c.t - BEFORE_S && f.t <= c.t + AFTER_S);
        serde_json::json!({ "t_s": f.t, "ms": f.ms, "update_ms": f.update_ms, "post_ms": f.post_ms, "rebuild_ms": f.rebuild_ms, "scene_ms": f.scene_ms, "map": sm.maps[f.map as usize],
            "roots": format!("{:?}", f.roots), "dark": f.dark, "crossing": near.map_or("", |c| c.label), "ms_from_crossing": near.map(|c| (f.t - c.t) * 1000.) })
    }).collect();
    spikes.truncate(200);
    Summary { average_ms, counted: counted.len(), median_ms: at(0.5), p99_ms: at(0.99), slowest_ms: sorted.last().copied().unwrap_or(0.), crossings, all_met, spikes }
}

pub(super) fn drive(
    mut c: Commands,
    mut sm: ResMut<StutterSmoke>,
    mut keys: ResMut<ButtonInput<KeyCode>>,
    mut s: ResMut<Simulation>,
    mut p: ResMut<Preferences>,
    mut session: ResMut<persistence::Session>,
    mut exit: MessageWriter<AppExit>,
) {
    let Some(path) = sm.result.clone() else { return };
    let sm = &mut *sm;
    if sm.done {
        return;
    }
    let now = Instant::now();
    let started = *sm.started.get_or_insert(now);
    let t = (now - started).as_secs_f32();
    // The frame that has just ended: the time between two beginnings of the same stage.
    if let Some(last) = sm.last_frame.replace(now) {
        let settling = sm.settle_until.is_some_and(|u| now < u);
        let map = sm.map_index(&s.game.map.clone());
        let part = |a: Option<Instant>, b: Option<Instant>| match (a, b) {
            (Some(a), Some(b)) if b >= a => (b - a).as_secs_f32() * 1000.,
            _ => 0.,
        };
        let (update_ms, post_ms) = (part(Some(last), sm.post_at), part(sm.post_at, sm.last_at));
        let (rebuild_ms, scene_ms) = (part(sm.rebuild_from, sm.rebuild_to), part(sm.scene_from, sm.scene_to));
        let (dark, roots) = (sm.dark_last, std::mem::take(&mut sm.roots_now));
        sm.frames.push(Frame { t, ms: (now - last).as_secs_f32() * 1000., update_ms, post_ms, rebuild_ms, scene_ms, map, counted: sm.live && !settling, dark, roots });
    }
    // A change of the player's map is a crossing, unless the script itself put him there.
    let here = s.game.map.clone();
    if sm.prev_map.is_empty() {
        sm.prev_map = here.clone();
    }
    let settling = sm.settle_until.is_some_and(|u| now < u);
    if here != sm.prev_map {
        if sm.live && !settling {
            let label = match sm.script.get(sm.at) {
                Some(Step::Cross { label, .. }) => *label,
                _ => "unscripted",
            };
            let row = sm.frames.len();
            let from = sm.prev_map.clone();
            sm.crossings.push(Crossing { label, row, t, from, to: here.clone() });
        }
        sm.prev_map = here;
    }
    for k in [KeyCode::ArrowDown, KeyCode::ArrowUp, KeyCode::ArrowRight, KeyCode::ArrowLeft] {
        keys.release(k);
    }
    let finish = |sm: &mut StutterSmoke, exit: &mut MessageWriter<AppExit>, session: &persistence::Session| {
        let sum = summarize(sm);
        let expected = sm.script.iter().filter(|s| matches!(s, Step::Cross { .. })).count();
        let walked = sm.checks.is_empty() && sm.crossings.len() >= expected;
        sm.check("the whole route was walked", walked, format!("{} crossings of {expected} walks", sm.crossings.len()));
        sm.check("every crossing's slowest frame is within 4 ms of the average", sum.all_met, format!("average {:.2} ms", sum.average_ms));
        let passed = sm.checks.iter().all(|c| c["passed"] == true);
        let json = serde_json::json!({ "passed": passed, "allowed_over_average_ms": ALLOWED_MS, "average_ms": sum.average_ms, "median_ms": sum.median_ms,
            "p99_ms": sum.p99_ms, "slowest_ms": sum.slowest_ms, "frames_counted": sum.counted, "frames_all": sm.frames.len(),
            "crossings": sum.crossings, "spikes_over_average_plus_allowed": sum.spikes, "checks": sm.checks, "pictures": sm.shots,
            "error": (!session.error.is_empty()).then(|| session.error.clone()) });
        let mut csv = String::from("t_s,ms,update_ms,post_ms,rebuild_ms,scene_ms,map,counted,dark,scenes,trees,pieces,loose,people,other\n");
        for f in &sm.frames {
            let r = f.roots;
            csv.push_str(&format!("{:.4},{:.3},{:.3},{:.3},{:.3},{:.3},{},{},{},{},{},{},{},{},{}\n", f.t, f.ms, f.update_ms, f.post_ms, f.rebuild_ms, f.scene_ms, sm.maps[f.map as usize], u8::from(f.counted),
                u8::from(f.dark), r.scenes, r.trees, r.pieces, r.loose, r.people, r.other));
        }
        let _ = std::fs::write(path.with_file_name("stutter-frames.csv"), csv);
        let _ = crate::smoke_report::write(path.clone(), serde_json::to_string_pretty(&json).unwrap_or_default());
        println!("stutter smoke: {} (average {:.2} ms, slowest {:.2} ms, {} crossings)", if passed { "PASS" } else { "FAIL" }, sum.average_ms, sum.slowest_ms, sm.crossings.len());
        sm.done = true;
        exit.write(if passed { AppExit::Success } else { AppExit::error() });
    };
    let Some(step) = sm.script.get(sm.at).cloned() else {
        finish(sm, &mut exit, &session);
        return;
    };
    match step {
        Step::Wait(ms) => {
            let from = *sm.step_from.get_or_insert(now);
            if (now - from).as_millis() >= u128::from(ms) {
                sm.next();
            }
        }
        Step::Setup => {
            session.state.play = Some(Play::Story);
            p.wild_encounters = false;
            sm.settle_until = Some(now + std::time::Duration::from_millis(6000));
            sm.live = true;
            s.place("pallet", Cell(12, 12), Some(Cell(0, -1)));
            sm.next();
        }
        Step::Place(map, x, y, facing) => {
            if sm.step_from.is_none() {
                s.place(map, Cell(x, y), Some(facing));
                sm.settle_until = Some(now + std::time::Duration::from_millis(SETTLE_MS as u64));
                sm.step_from = Some(now);
            } else if !sm.settle_until.is_some_and(|u| now < u) {
                sm.next();
            }
        }
        Step::Cross { label, key, to, then_ms } => {
            let from = *sm.step_from.get_or_insert(now);
            // The pieces of the map the walk starts on have settled (the steps before it left the player standing).
            if let Some(a) = sm.arrived {
                if (now - a).as_millis() >= u128::from(then_ms) {
                    sm.next();
                } else {
                    keys.press(key);
                }
            } else if s.game.map == to {
                sm.arrived = Some(now);
                if then_ms == 0 {
                    sm.next();
                } else {
                    keys.press(key);
                }
            } else if (now - from).as_secs_f32() > LIMIT_S {
                sm.check(&format!("{label}: reached {to}"), false, format!("still on {} after {LIMIT_S} s", s.game.map));
                sm.next();
            } else {
                keys.press(key);
            }
        }
        Step::Shot(name) => {
            if sm.step_from.is_none() {
                c.spawn(Screenshot::primary_window()).observe(save_to_disk(path.with_file_name(format!("{name}.png"))));
                sm.shots.push(format!("{name}.png"));
                // A picture's own cost is not the game's: its frames are left out, and the walk goes on after them.
                sm.settle_until = Some(now + std::time::Duration::from_millis(1500));
                sm.step_from = Some(now);
            } else if !sm.settle_until.is_some_and(|u| now < u) {
                sm.next();
            }
        }
    }
}

/// The start of PostUpdate: the game's own systems of this frame are over.
pub(super) fn mark_post(mut sm: ResMut<StutterSmoke>) {
    if sm.result.is_some() {
        sm.post_at = Some(Instant::now());
    }
}

/// The end of the main world's schedule (Last): what follows is the render world's extract, the render and the present.
pub(super) fn mark_last(mut sm: ResMut<StutterSmoke>, fade: Res<super::fade::Fade>) {
    if sm.result.is_some() {
        sm.last_at = Some(Instant::now());
        sm.dark_last = fade.alpha() >= 1.;
    }
}

/// The start of PostUpdate, after every system that spawns: the scene roots made this frame (the scene spawner makes their
/// entities in the SpawnScene schedule that has just run), counted by what made them.
pub(super) fn count_roots(
    mut sm: ResMut<StutterSmoke>,
    made: Query<(Option<&super::presentation::MapPiece>, Option<&super::presentation::BorderTree>, Option<&super::presentation::LetsGoScene>, Option<&super::models::Character>), Added<SceneRoot>>,
) {
    if sm.result.is_none() {
        return;
    }
    let mut r = Roots::default();
    for (piece, tree, scene, person) in &made {
        match (scene.is_some(), tree.is_some(), person.is_some(), piece.map(|p| p.0)) {
            (true, ..) => r.scenes += 1,
            (_, true, ..) => r.trees += 1,
            (_, _, true, _) => r.people += 1,
            (_, _, _, Some(0)) => r.loose += 1,
            (_, _, _, Some(_)) => r.pieces += 1,
            _ => r.other += 1,
        }
    }
    sm.roots_now = r;
}

/// Around `presentation::rebuild`: the time it takes with the commands it queued applied (the sync point before the next mark).
pub(super) fn mark_rebuild_start(mut sm: ResMut<StutterSmoke>) {
    if sm.result.is_some() {
        sm.rebuild_from = Some(Instant::now());
    }
}
pub(super) fn mark_rebuild_end(mut sm: ResMut<StutterSmoke>) {
    if sm.result.is_some() {
        sm.rebuild_to = Some(Instant::now());
    }
}
/// Around the scene spawner, which makes the entities of every Let's Go scene spawned this frame.
pub(super) fn mark_scene_start(mut sm: ResMut<StutterSmoke>) {
    if sm.result.is_some() {
        sm.scene_from = Some(Instant::now());
    }
}
pub(super) fn mark_scene_end(mut sm: ResMut<StutterSmoke>) {
    if sm.result.is_some() {
        sm.scene_to = Some(Instant::now());
    }
}

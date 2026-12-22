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
//! Result `stutter-smoke-result.json`, frames `stutter-frames.csv` (with the entities each source made and the scene time shared by them), what each
//! rebuild spent queueing, by source, `stutter-spans.csv`, pictures `stutter-*.png`; exit 1 on failure.
use super::{Preferences, Simulation, persistence};
use bevy::prelude::*;
use bevy::render::view::screenshot::{Screenshot, save_to_disk};
use firered_native_prototype::Cell;
use firered_native_prototype::core::Play;
use firered_native_prototype::riding::Mount;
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
    /// RED on the bicycle (`true`, as the BICYCLE puts him on it: `Mount::bicycle()`) or on foot (`false`), where he stands.
    Bicycle(bool),
    /// A check that he is on the bicycle (the field drops a ride whose model is missing: that run must say so, not walk on foot).
    OnBicycle(&'static str),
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
    /// The pieces and the people's models made ahead of a border, hidden (`presentation::SceneAhead`); not in `pieces` and `people`.
    ahead_pieces: u16,
    ahead_people: u16,
    /// The entities each source's scenes made (the scene roots and everything under them), in the same order: the scene
    /// spawner's cost follows entities, not roots, so `attributed` shares a frame's scene time by them.
    ents: [u32; 6],
}

/// The scene spawner's time of a frame shared by the entities each source made: [terrain (Let's Go area scenes), scenery (border
/// trees, a map's kit pieces, loose pieces), models (people and Pokemon models), other] in milliseconds. An estimate by
/// proportion: the spawner is one system, so its time cannot be read per source.
fn attributed(scene_ms: f32, r: &Roots) -> [f32; 4] {
    let e = r.ents;
    let total: u32 = e.iter().sum();
    if total == 0 {
        return [0.; 4];
    }
    let share = |n: u32| scene_ms * n as f32 / total as f32;
    [share(e[0]), share(e[1] + e[2] + e[3]), share(e[4]), share(e[5])]
}

/// What one `presentation::rebuild` spent queueing its commands, by source, in milliseconds (the commands are applied later; the
/// frame log's `rebuild_ms` has that). terrain: the ground, blocks, floors, ponds, ledge lips, mats, markers. scenery: the Let's Go
/// area scenes queued, kit fillers, doors, grass and the border fill (also in `border_fill`). people: everyone drawn except their
/// models. models: the `models::spawn` calls (people's and Pokemon models; their scenes are made by the scene spawner later).
#[derive(Clone, Debug, Default)]
pub(super) struct RebuildSpans {
    pub map: String,
    pub crossing: bool,
    pub terrain: f32,
    pub scenery: f32,
    pub scene_queue: f32,
    pub border_fill: f32,
    pub people: f32,
    pub models: f32,
    pub total: f32,
    pub scenes_queued: usize,
    pub people_made: usize,
}

/// The render world's time per frame (`stutter-render.csv`): stamps in the Render schedule's sets, so a frame with little work on the
/// main thread and a long frame time can be told to be the render side's (extract is the gap before the frame's first stamp).
static RENDER_BASE: std::sync::OnceLock<Instant> = std::sync::OnceLock::new();
/// The sets of the Render schedule the frame is cut into (each column is the time between two stamps). `Prepare` is cut into its parts
/// (`PrepareResources`, `PrepareResourcesCollectPhaseBuffers`, `PrepareResourcesFlush`, `PrepareBindGroups`; `prep_rest` is what is left
/// of the set after them), as a frame of 60-110 ms in it has to be told to a part.
const RENDER_SETS: [&str; 13] = ["extract_cmds", "assets", "meshes", "views", "queue", "sort", "prep_res", "prep_phase", "prep_flush", "bindgroups", "prep_rest", "render", "cleanup"];
const NSTAMP: usize = RENDER_SETS.len() + 1;
static RENDER: std::sync::Mutex<(Vec<[f32; NSTAMP]>, [f32; NSTAMP])> = std::sync::Mutex::new((Vec::new(), [0.; NSTAMP]));
static STARTED_MS: std::sync::Mutex<f32> = std::sync::Mutex::new(0.);
fn clock_ms() -> f32 {
    RENDER_BASE.get_or_init(Instant::now).elapsed().as_secs_f32() * 1000.
}
/// Seconds since the smoke's start (as the frame log's `t_s`), for the log lines of other modules.
pub(super) fn seconds() -> f32 {
    (clock_ms() - STARTED_MS.lock().map_or(0., |v| *v)) / 1000.
}
fn render_stamp(i: usize) {
    if let Ok(mut r) = RENDER.lock() {
        let now = clock_ms();
        if i == 0 {
            let done = r.1;
            if done[NSTAMP - 1] > 0. {
                if r.0.len() < 60000 {
                    r.0.push(done);
                } else {
                    RENDER_DROPPED.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                }
            }
            r.1 = [0.; NSTAMP];
        }
        r.1[i] = now;
    }
}
/// Times the process was late to a 2 ms sleep by more than `STALL_MS` (`stutter-stalls.csv`: when, how late): a thread that does nothing
/// but sleep and look at the clock. A stall it shares with the frame's slow system is the machine's (the process not given the CPU, or
/// the whole PC busy), not the system's own work; a slow system with no stall beside it is the system's.
static STALLS: std::sync::Mutex<Vec<(f32, f32)>> = std::sync::Mutex::new(Vec::new());
const STALL_MS: f32 = 30.;
/// The render frames and the stalls past their logs' caps (60000, 20000): not kept, counted, and said in a slow frame's line.
static RENDER_DROPPED: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
static STALLS_DROPPED: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
/// Starts the probe once per process (the stutter smoke and the battle looks smoke both ask for it).
pub(super) fn start_stall_probe() {
    static STARTED: std::sync::Once = std::sync::Once::new();
    STARTED.call_once(|| {
        clock_ms();
        spawn_stall_probe();
    });
}
fn spawn_stall_probe() {
    std::thread::Builder::new().name("stall-probe".into()).spawn(|| loop {
        let t0 = Instant::now();
        std::thread::sleep(std::time::Duration::from_millis(2));
        let late = t0.elapsed().as_secs_f32() * 1000. - 2.;
        if late > STALL_MS {
            if let Ok(mut v) = STALLS.lock() {
                if v.len() < 20000 {
                    v.push((clock_ms(), late));
                } else {
                    STALLS_DROPPED.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                }
            }
        }
    })
    .expect("the stall probe's thread could not be started");
}
/// What the machine and the render world did beside one main-world frame (`from` to `to`), for a slow frame's line in the battle looks
/// smoke: the stall probe's lateness that overlaps the frame (a late probe: the process was not given the CPU) and the render world's
/// frame that overlaps it most, with its slowest set (the render world runs beside the main world, bevy_render 0.17.3 pipelined_rendering.rs;
/// `views` holds the window's next picture being asked for, `render` the submit and the present).
pub(super) fn machine_beside(from: Instant, to: Instant) -> String {
    let base = *RENDER_BASE.get_or_init(Instant::now);
    let at = |i: Instant| i.saturating_duration_since(base).as_secs_f32() * 1000.;
    let (a, b) = (at(from), at(to));
    let stall = STALLS.lock().expect("the stall log's lock (a thread panicked holding it)").iter().filter(|(t, late)| *t > a && t - late - 2. < b).map(|(_, late)| *late).fold(0f32, f32::max);
    let probe = if stall > 0. { format!("the stall probe was {stall:.0} ms late in it") } else { format!("the stall probe was never more than {STALL_MS:.0} ms late in it") };
    let frames = RENDER.lock().expect("the render log's lock (a thread panicked holding it)").0.clone();
    let overlap = |f: &[f32; NSTAMP]| (f[NSTAMP - 1].min(b) - f[0].max(a)).max(0.);
    let render = frames.iter().filter(|f| overlap(f) > 0.).max_by(|x, y| overlap(x).total_cmp(&overlap(y))).map(|f| {
        let (k, ms) = (0..NSTAMP - 1).map(|k| (k, f[k + 1] - f[k])).max_by(|x, y| x.1.total_cmp(&y.1)).expect("a render frame has sets");
        format!("the render frame beside it took {:.0} ms, most in `{}` ({ms:.0} ms)", f[NSTAMP - 1] - f[0], RENDER_SETS[k])
    });
    let dropped = (RENDER_DROPPED.load(std::sync::atomic::Ordering::Relaxed), STALLS_DROPPED.load(std::sync::atomic::Ordering::Relaxed));
    let lost = if dropped != (0, 0) { format!(" ({} render frames and {} stalls past the logs' caps were not kept)", dropped.0, dropped.1) } else { String::new() };
    match render {
        Some(r) => format!("{probe}; {r}{lost}"),
        None => format!("{probe}; no render frame was stamped beside it{lost}"),
    }
}
fn stalls_csv() -> String {
    let started = STARTED_MS.lock().map_or(0., |v| *v);
    let mut out = String::from("t_s,late_ms\n");
    for (t, late) in STALLS.lock().map(|v| v.clone()).unwrap_or_default() {
        out.push_str(&format!("{:.4},{:.1}\n", (t - started) / 1000., late));
    }
    out
}
/// The render world's stamps: only in a smoke run (`true`); in normal play the plugin adds nothing to the render schedule.
pub(super) struct RenderMarks(pub bool);
impl Plugin for RenderMarks {
    fn build(&self, _: &mut App) {}
    fn finish(&self, app: &mut App) {
        use bevy::render::{Render, RenderApp, RenderSystems as S};
        if !self.0 {
            return;
        }
        let Some(render) = app.get_sub_app_mut(RenderApp) else { return };
        render.add_systems(Render, (|| render_stamp(0)).before(S::ExtractCommands));
        render.add_systems(Render, (|| render_stamp(1)).after(S::ExtractCommands));
        render.add_systems(Render, (|| render_stamp(2)).after(S::PrepareAssets));
        render.add_systems(Render, (|| render_stamp(3)).after(S::PrepareMeshes));
        render.add_systems(Render, (|| render_stamp(4)).after(S::ManageViews));
        render.add_systems(Render, (|| render_stamp(5)).after(S::Queue));
        render.add_systems(Render, (|| render_stamp(6)).after(S::PhaseSort));
        render.add_systems(Render, (|| render_stamp(7)).after(S::PrepareResources));
        render.add_systems(Render, (|| render_stamp(8)).after(S::PrepareResourcesCollectPhaseBuffers));
        render.add_systems(Render, (|| render_stamp(9)).after(S::PrepareResourcesFlush));
        render.add_systems(Render, (|| render_stamp(10)).after(S::PrepareBindGroups));
        render.add_systems(Render, (|| render_stamp(11)).after(S::Prepare));
        render.add_systems(Render, (|| render_stamp(12)).after(S::Render));
        render.add_systems(Render, (|| render_stamp(13)).after(S::Cleanup));
    }
}
fn render_csv() -> String {
    let started = STARTED_MS.lock().map_or(0., |v| *v);
    let mut out = format!("t_s,gap_ms,{},total_ms{}", RENDER_SETS.join(","), "\n");
    let (mut last_end, frames) = (0f32, RENDER.lock().map(|r| r.0.clone()).unwrap_or_default());
    for f in frames {
        let mut line = format!("{:.4},{:.3}", (f[0] - started) / 1000., if last_end > 0. { f[0] - last_end } else { 0. });
        // set k's time: its stamp less the one before (the first from the frame's start)
        for k in 0..NSTAMP - 1 {
            line.push_str(&format!(",{:.3}", f[k + 1] - f[k]));
        }
        line.push_str(&format!(",{:.3}\n", f[NSTAMP - 1] - f[0]));
        out.push_str(&line);
        last_end = f[NSTAMP - 1];
    }
    out
}
static SPANS: std::sync::Mutex<Vec<RebuildSpans>> = std::sync::Mutex::new(Vec::new());
/// Keeps one rebuild's spans for the log (`stutter-spans.csv`, written when the smoke finishes).
pub(super) fn record_spans(s: RebuildSpans) {
    if let Ok(mut v) = SPANS.lock() {
        if v.len() < 4000 {
            v.push(s);
        }
    }
}
fn spans_csv() -> String {
    let mut out = String::from("n,map,crossing,total_ms,terrain_ms,scenery_ms,scene_queue_ms,border_fill_ms,people_ms,models_ms,scenes_queued,people_made\n");
    if let Ok(v) = SPANS.lock() {
        for (n, r) in v.iter().enumerate() {
            out.push_str(&format!("{n},{},{},{:.3},{:.3},{:.3},{:.3},{:.3},{:.3},{:.3},{},{}\n", r.map, u8::from(r.crossing), r.total, r.terrain, r.scenery,
                r.scene_queue, r.border_fill, r.people, r.models, r.scenes_queued, r.people_made));
        }
    }
    out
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

/// The walk the smoke takes, in order. The crossings labelled " bicycle #n" come last: the base build players have walks its own
/// older script, which has none of them, so they are told for the build under test alone (tools/stutter_paired.py).
fn walk_script() -> Vec<Step> {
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
    // C13's gap (12-21): the crossings of a rider. Route 17 into Route 18 down the Cycling Road (the crossing the node budget and
    // the reach of the pause mend), and Route 1 into Viridian City on the bicycle.
    // (12,150): the lane's last ten cells (the middle of the road has cells a rider cannot pass; the game's own rules decide, see the test below).
    // He mounts first and the Place after it settles three seconds, so a ride the field drops (no bicycle model) shows in the check.
    // C13's second gap (12-21): a border that brings many maps. Celadon City into Route 7 on foot (the five-map border: the walker
    // is at the far side of Celadon's east edge, so the crossing makes Route 7 and the maps seen past it), then, on the bicycle,
    // Saffron City's connection back into Route 7 (the bicycle covers the planner's reach faster). Like the bicycle ones, the base
    // build's old script has neither, so they come after its walk and are told for the build under test alone.
    s.push(Step::Place("celadon", 55, 13, Cell(1, 0)));
    s.push(Step::Cross { label: "celadon->route7 five maps #1", key: KeyCode::ArrowRight, to: "route7", then_ms: 1500 });
    s.push(Step::Bicycle(true));
    s.push(Step::Place("saffron_connection", 3, 20, Cell(-1, 0)));
    s.push(Step::OnBicycle("saffron_connection->route7 bicycle #2"));
    s.push(Step::Cross { label: "saffron_connection->route7 bicycle #2", key: KeyCode::ArrowLeft, to: "route7", then_ms: 1500 });
    s.push(Step::Place("route17", 12, 150, Cell(0, 1)));
    s.push(Step::OnBicycle("route17->route18 bicycle #1"));
    s.push(Step::Cross { label: "route17->route18 bicycle #1", key: KeyCode::ArrowDown, to: "route18", then_ms: 1500 });
    s.push(Step::Place("route1", 12, 4, Cell(0, -1)));
    s.push(Step::OnBicycle("route1->viridian bicycle #1"));
    s.push(Step::Cross { label: "route1->viridian bicycle #1", key: KeyCode::ArrowUp, to: "viridian", then_ms: 1500 });
    s.push(Step::Bicycle(false));
    s.push(Step::Wait(500));
    s
}

impl StutterSmoke {
    pub fn new(enabled: bool, result: PathBuf) -> Self {
        let s = walk_script();
        if enabled {
            start_stall_probe();
        }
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
        let mut by = [0f32; 4];
        for f in &window {
            for (a, b) in by.iter_mut().zip(attributed(f.scene_ms, &f.roots)) {
                *a += b;
            }
        }
        // What was made ahead of this crossing (the 20 seconds before it), and what its own frames made: the pieces and the people's
        // models the crossing makes itself are the scenes the build ahead did not get to.
        let ahead_before = sm.frames.iter().filter(|f| f.t < c.t && f.t >= c.t - 20.).fold((0u32, 0u32), |n, f| (n.0 + u32::from(f.roots.ahead_pieces), n.1 + u32::from(f.roots.ahead_people)));
        let at_crossing = sm.frames.get(c.row.saturating_sub(1)..(c.row + 2).min(sm.frames.len())).unwrap_or(&[]).iter().fold((0u32, 0u32, String::new()), |n, f| (n.0.max(u32::from(f.roots.pieces)), n.1.max(u32::from(f.roots.people)), format!("{} [{:?}]", n.2, f.roots)));
        let by_source = format!("terrain {:.1}, scenery {:.1}, models {:.1}, other {:.1}", by[0], by[1], by[2], by[3]);
        crossings.push(serde_json::json!({ "label": c.label, "from": c.from, "to": c.to, "t_s": c.t, "frames": window.len(),
            "slowest_ms": max_ms, "slowest_update_ms": worst.map_or(0., |f| f.update_ms), "slowest_post_ms": worst.map_or(0., |f| f.post_ms),
            "slowest_rebuild_ms": worst.map_or(0., |f| f.rebuild_ms), "slowest_scene_ms": worst.map_or(0., |f| f.scene_ms),
            "slowest_hidden_ms": hidden, "slowest_roots": worst.map_or(String::new(), |f| format!("{:?}", f.roots)),
            "roots_in_window": window.iter().map(|f| u32::from(f.roots.scenes + f.roots.trees + f.roots.pieces + f.roots.loose + f.roots.people + f.roots.other + f.roots.ahead_pieces + f.roots.ahead_people)).sum::<u32>(),
            "window_scene_ms_by_source": by_source,
            "ahead_pieces_before": ahead_before.0, "ahead_people_before": ahead_before.1,
            "crossing_frame_pieces": at_crossing.0, "crossing_frame_people": at_crossing.1, "crossing_frame_roots": at_crossing.2,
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
    let started = *sm.started.get_or_insert_with(|| {
        if let Ok(mut v) = STARTED_MS.lock() {
            *v = clock_ms();
        }
        now
    });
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
        // The build ahead (presentation::SceneAhead) leaves a border's crossing only the budget of kit pieces: the frames around it make no
        // more of a map's scene roots than `release_pieces` gives in a frame.
        let over: Vec<String> = sum.crossings.iter()
            .filter(|c| !c["label"].as_str().is_some_and(|l| l.starts_with("door")) && c["crossing_frame_pieces"].as_u64().unwrap_or(0) > super::presentation::PIECES_PER_FRAME as u64)
            .map(|c| c["label"].to_string())
            .collect();
        sm.check("a border's crossing frames make no more kit pieces than the budget", over.is_empty(), over.join(", "));
        let passed = sm.checks.iter().all(|c| c["passed"] == true);
        let json = serde_json::json!({ "passed": passed, "allowed_over_average_ms": ALLOWED_MS, "average_ms": sum.average_ms, "median_ms": sum.median_ms,
            "p99_ms": sum.p99_ms, "slowest_ms": sum.slowest_ms, "frames_counted": sum.counted, "frames_all": sm.frames.len(),
            "crossings": sum.crossings, "spikes_over_average_plus_allowed": sum.spikes, "checks": sm.checks, "pictures": sm.shots,
            "error": (!session.error.is_empty()).then(|| session.error.clone()) });
        let mut csv = String::from("t_s,ms,update_ms,post_ms,rebuild_ms,scene_ms,map,counted,dark,scenes,trees,pieces,loose,people,other,e_scenes,e_trees,e_pieces,e_loose,e_people,e_other,scene_ms_terrain,scene_ms_scenery,scene_ms_models,scene_ms_other,ahead_pieces,ahead_people\n");
        for f in &sm.frames {
            let r = f.roots;
            let (e, at) = (r.ents, attributed(f.scene_ms, &r));
            csv.push_str(&format!("{:.4},{:.3},{:.3},{:.3},{:.3},{:.3},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{:.3},{:.3},{:.3},{:.3},{},{}\n", f.t, f.ms, f.update_ms, f.post_ms, f.rebuild_ms, f.scene_ms, sm.maps[f.map as usize], u8::from(f.counted),
                u8::from(f.dark), r.scenes, r.trees, r.pieces, r.loose, r.people, r.other, e[0], e[1], e[2], e[3], e[4], e[5], at[0], at[1], at[2], at[3], r.ahead_pieces, r.ahead_people));
        }
        let _ = std::fs::write(path.with_file_name("stutter-frames.csv"), csv);
        let _ = std::fs::write(path.with_file_name("stutter-spans.csv"), spans_csv());
        let _ = std::fs::write(path.with_file_name("stutter-render.csv"), render_csv());
        let _ = std::fs::write(path.with_file_name("stutter-stalls.csv"), stalls_csv());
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
            // A player who walks to Viridian City and Route 2 has a partner (Oak stops one who has none at Pallet Town's north edge). With no
            // party the quick start's own prompt ("Choose your partner", slice_start::needs_starter) stayed in the box of every
            // picture of the walk (C13, 12-06). The partner is given as the quick start gives it: EventScript_ChoseStarter.
            // A partner that cannot be given ends the run here, by name: the walk is not taken without one.
            if let Err(e) = super::slice_start::give(&mut session, 0) {
                sm.check("the walk's player has a partner", false, e);
                finish(sm, &mut exit, &session);
                return;
            }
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
        Step::Bicycle(on) => {
            s.game.mount = on.then(Mount::bicycle);
            sm.next();
        }
        Step::OnBicycle(label) => {
            let on = s.game.mount.is_some_and(|m| m.species == Mount::BICYCLE);
            sm.check(&format!("{label}: on the bicycle"), on, format!("mount {:?} on {}", s.game.mount, s.game.map));
            sm.next();
        }
        Step::Shot(name) => {
            if sm.step_from.is_none() {
                crate::flat_check::shoot(&mut c, path.with_file_name(format!("{name}.png")));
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
    made: Query<(Entity, Option<&super::presentation::MapPiece>, Option<&super::presentation::BorderTree>, Option<&super::presentation::LetsGoScene>, Option<&super::models::Character>, Option<&super::presentation::AheadPiece>, Option<&super::presentation::AheadPerson>), Added<SceneRoot>>,
    children: Query<&Children>,
) {
    if sm.result.is_none() {
        return;
    }
    let mut r = Roots::default();
    for (e, piece, tree, scene, person, held_piece, held_person) in &made {
        let made_here = 1 + children.iter_descendants(e).count() as u32;
        let slot = match (scene.is_some(), tree.is_some(), person.is_some(), piece.map(|p| p.0)) {
            (true, ..) => 0,
            (_, true, ..) => 1,
            (_, _, true, _) => 4,
            (_, _, _, Some(0)) => 3,
            (_, _, _, Some(_)) => 2,
            _ => 5,
        };
        r.ents[slot] += made_here;
        match slot {
            0 => r.scenes += 1,
            1 => r.trees += 1,
            4 if held_person.is_some() => r.ahead_people += 1,
            4 => r.people += 1,
            3 => r.loose += 1,
            2 if held_piece.is_some() => r.ahead_pieces += 1,
            2 => r.pieces += 1,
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_scene_time_is_shared_by_the_entities_each_source_made() {
        let none = Roots::default();
        assert_eq!(attributed(10., &none), [0.; 4]);
        // 600 entities of area scenes, 300 of trees and pieces, 100 of people models: 60 / 30 / 10 of 10 ms.
        let r = Roots { ents: [600, 200, 50, 50, 100, 0], ..Roots::default() };
        let a = attributed(10., &r);
        assert!((a[0] - 6.).abs() < 1e-4 && (a[1] - 3.).abs() < 1e-4 && (a[2] - 1.).abs() < 1e-4 && a[3] == 0.);
        assert!((a.iter().sum::<f32>() - 10.).abs() < 1e-4, "every millisecond is somebody's");
    }

    #[test]
    fn a_slow_frame_is_told_the_render_frame_and_the_stall_beside_it() {
        // The render schedule's own stamps (render_stamp, as RenderMarks adds them), one frame whose `render` set (submit and present) is slow.
        let from = Instant::now();
        for i in 0..NSTAMP {
            if i == 12 {
                std::thread::sleep(std::time::Duration::from_millis(60));
            }
            render_stamp(i);
        }
        render_stamp(0);
        let to = Instant::now();
        let told = machine_beside(from, to);
        assert!(told.starts_with("the stall probe was never more than 30 ms late in it; the render frame beside it took "), "{told}");
        assert!(told.contains(", most in `render` ("), "{told}");
        // A probe that woke late inside the frame is named with its lateness; one that slept before the frame is not.
        STALLS.lock().unwrap().push((clock_ms() - 1., 40.));
        let late = machine_beside(from, Instant::now());
        assert!(late.starts_with("the stall probe was 40 ms late in it; "), "{late}");
        let after = Instant::now();
        std::thread::sleep(std::time::Duration::from_millis(2));
        assert!(machine_beside(after, Instant::now()).starts_with("the stall probe was never more than 30 ms late in it; no render frame was stamped beside it"));
    }

    /// C13 (12-06): the quick start's "Choose your partner" prompt stood in every picture of the walk, because the smoke's
    /// Story game had no party while quick start was on. The smoke's own Setup step, run by `drive` on the game's real data
    /// and with the smoke's own preferences, now leaves the player with the partner the quick start gives
    /// (EventScript_ChoseStarter: BULBASAUR at level 5), so `needs_starter` no longer holds and the hud has no prompt to draw.
    #[test]
    fn the_walk_holds_the_bicycle_crossings_after_the_foot_ones() {
        let script = walk_script();
        let label = |s: &Step| if let Step::Cross { label, .. } = s { Some(*label) } else { None };
        let labels: Vec<&str> = script.iter().filter_map(label).collect();
        let five = labels.iter().position(|l| *l == "celadon->route7 five maps #1").expect("the Route 7 foot crossing in the walk");
        assert_eq!(five, 18, "the base build's 18 crossings come first, then the Route 7 foot one");
        let first_bike = labels.iter().position(|l| l.contains(" bicycle #")).expect("a bicycle crossing in the walk");
        assert!(labels[first_bike..].iter().all(|l| l.contains(" bicycle #")), "the bicycle crossings come last, so the base build's foot walk is a prefix of the same order: {labels:?}");
        assert_eq!(&labels[first_bike..], ["saffron_connection->route7 bicycle #2", "route17->route18 bicycle #1", "route1->viridian bicycle #1"]);
        for (want, to) in [("saffron_connection->route7 bicycle #2", "route7"), ("route17->route18 bicycle #1", "route18"), ("route1->viridian bicycle #1", "viridian")] {
            let at = script.iter().position(|s| label(s) == Some(want)).unwrap();
            assert!(matches!(script[at], Step::Cross { to: t, .. } if t == to), "{want} ends on {to}");
            assert!(matches!(script[at - 1], Step::OnBicycle(l) if l == want), "{want}: checked on the bicycle just before it");
            let mounted = script[..at].iter().rposition(|s| matches!(s, Step::Bicycle(_))).map(|i| matches!(script[i], Step::Bicycle(true)));
            assert_eq!(mounted, Some(true), "{want}: he is on the bicycle when it starts");
        }
        assert!(matches!(script[script.len() - 2], Step::Bicycle(false)), "he gets off at the end");
        let expected = script.iter().filter(|s| matches!(s, Step::Cross { .. })).count();
        assert_eq!(expected, 22, "18 crossings and doors of the base build's walk + the Route 7 foot one + 3 bicycle ones");
    }

    /// The Route 7 foot walk reaches its border by the game's own rules.
    #[test]
    fn the_celadon_walk_crosses_into_route_7_on_foot() {
        let world = firered_native_prototype::World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        let mut game = firered_native_prototype::Game::new(&world, "celadon");
        game.position = Cell(55, 13);
        game.facing = Cell(1, 0);
        let mut ticks = 0;
        while game.map == "celadon" && ticks < 4000 {
            game.tick(&world, firered_native_prototype::Input { direction: Some(Cell(1, 0)), run: false, interact: false });
            ticks += 1;
        }
        assert_eq!(game.map, "route7", "on {} at {:?} after {ticks} ticks", game.map, game.position);
    }

    /// The bicycle walks reach their borders by the game's own rules: from where the script puts him, holding the arrow the script holds,
    /// the bicycle (Route 17's Cycling Road slope pulls it down) ends on the map the crossing names.
    #[test]
    fn the_bicycle_walks_cross_their_borders() {
        let world = firered_native_prototype::World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        for (map, x, y, facing, held, to) in [("saffron_connection", 3, 20, Cell(-1, 0), Cell(-1, 0), "route7"), ("route17", 12, 150, Cell(0, 1), Cell(0, 1), "route18"), ("route1", 12, 4, Cell(0, -1), Cell(0, -1), "viridian")] {
            let mut game = firered_native_prototype::Game::new(&world, map);
            game.position = Cell(x, y);
            game.facing = facing;
            game.mount = Some(Mount::bicycle());
            let mut ticks = 0;
            while game.map == map && ticks < 4000 {
                game.tick(&world, firered_native_prototype::Input { direction: Some(held), run: false, interact: false });
                ticks += 1;
            }
            assert_eq!(game.map, to, "{map} from ({x},{y}) holding {held:?}: on {} at {:?} after {ticks} ticks", game.map, game.position);
        }
    }

    #[test]
    fn the_walks_player_has_a_partner_so_the_quick_starts_prompt_is_not_up() {
        let world = firered_native_prototype::World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        let mut game = firered_native_prototype::Game::new(&world, "pallet");
        let session = persistence::Session::new_game(Default::default(), &mut game, &world);
        let bulbasaur = *session.data.ids.get("SPECIES_BULBASAUR").expect("SPECIES_BULBASAUR");
        // The smoke's preferences (main.rs, `stutter_smoke`): quick start on.
        let mut prefs = Preferences::load(Default::default());
        prefs.quick_start = true;
        assert!(super::super::slice_start::needs_starter(&prefs, &session), "before Setup the empty party asks for a partner");
        let mut app = App::new();
        app.add_message::<AppExit>()
            .init_resource::<ButtonInput<KeyCode>>()
            .insert_resource(Simulation {
                went_through: false,
                free: firered_native_prototype::free::Controller::new(&game),
                free_vector: [0.; 2],
                free_active: false,
                free_prev: None,
                world: world.clone(),
                game,
                displayed: Vec3::ZERO,
                blend: true,
                ticks: 0,
                accumulator: 0.,
                controls: firered_native_prototype::Input::default(),
                moving: false,
                dirty: false,
            })
            .insert_resource(session)
            .insert_resource(prefs)
            // The walk's own first steps; the Wait after Setup keeps `drive` from reaching the end of the script.
            .insert_resource(StutterSmoke { result: Some(PathBuf::from("stutter-smoke-result.json")), script: vec![Step::Setup, Step::Wait(u32::MAX)], ..default() })
            .add_systems(Update, drive);
        app.update();
        let sm = app.world().resource::<StutterSmoke>();
        assert_eq!(sm.at, 1, "Setup ran and the walk went on to its next step");
        assert!(sm.checks.is_empty(), "no check failed: {:?}", sm.checks);
        assert!(!sm.done, "the run did not end");
        let session = app.world().resource::<persistence::Session>();
        let prefs = app.world().resource::<Preferences>();
        assert_eq!(session.state.play, Some(Play::Story));
        assert_eq!(session.state.party.len(), 1, "one partner");
        assert_eq!((session.state.party[0].species, session.state.party[0].level), (bulbasaur, 5), "BULBASAUR at level 5, as EventScript_ChoseStarter gives it");
        assert!(!super::super::slice_start::needs_starter(prefs, session), "with a partner the quick start's prompt is not up");
    }
}

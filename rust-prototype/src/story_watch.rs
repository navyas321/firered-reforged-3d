//! The play test's watcher (0.18.0, piece 2): on whenever `--story-smoke` is, beside the story smoke. A leg is played once from a saved
//! state and ends at its beat or at a bug record; this module writes the record the moment a bug is hit, so the runner (tools/playtest.ps1)
//! and the builders waiting for work never wait for a run to end on its own.
//!
//! - `story-progress.json`, written whole and then renamed every two seconds and at every beat: the build, the leg, the beat, the act, the
//!   frame, the map and cell, the last line said, the script's label, the battle's turn, the level a Train act in hand trains to.
//! - `story-fault.json`, written at once by the first of: a `panic` (the panic hook), a `script-error`, `stuck` (7200 frames in which nothing
//!   of the map, the cell, the last line, the script's label, the battle's turn and the act changed), `battle-endless` (one battle past
//!   150 turns), `warp-unwalkable` (after a map change or a load the player stands where the game's own rule lets nobody walk),
//!   `flag-not-set` (the leg's end beat is reached and a proof of playtest-route.json is not in the game's state: story_route.rs), and
//!   `beat-timeout` (story_smoke.rs's own guard, the last one). With the record: the picture (`story-stopped.png`) and the state the game
//!   stood in (`story-fault-state.json`, when the game could save one). The run then ends.
//! - `story-spikes.json`: a frame in which the GAME's own work took over 500 ms (the worst per map), outside the two seconds after a map
//!   change; the run plays on and the runner files each row. The game's own work is its slowest timed system in the frame
//!   (`title_gate::system_time`), no more than the process's CPU time in it: a frame's wall time also holds the PC's load (other games, an
//!   import, paging) and the walker's own work, and the same map measured 10 to 100 times apart between runs with no game system slow
//!   (T1 of reports/bug-triage-2026-12-14.md). Real hitches are judged by C13, the paired stutter check, not here.
//! - `story-slow-frames.json`: every other frame over 500 ms (the worst per map), with why it is not the game's: the start (LOAD GAME or
//!   NEW GAME until the scenery reports loaded), a picture of the walker's being taken and written, the walker's own work (a state saved,
//!   a search of the world for a way: `story_smoke::drive`'s own time), or the game's own work in it under the bar. Never filed.
//!
//! Faults found by the game itself only; a game that ended with no result at all, or was killed, is the runner's to record (`game-died`).
use super::story_route::{self, Facts};
use super::story_smoke::{self, StorySmoke};
use super::{Simulation, battle_screen, evolution_screen, field_screen, hall_of_fame_screen, persistence};
use bevy::prelude::*;
use bevy::render::view::screenshot::{Screenshot, save_to_disk};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

/// Frames with nothing changing after which a run is stuck (30 seconds at the runner's 240 frames a second).
pub(super) const STUCK_FRAMES: u32 = 7200;
/// The same in wall time (audit 12-16): a walker that searches for a way each frame runs at 2 to 16 frames a second, and 7200 frames
/// then outlasted the leg's whole clock (5 rounds, 61 min, stood to the clock). Nothing changing for this long is stuck too.
pub(super) const STUCK_SECONDS: f64 = 45.0;

/// Whether a print still for `frames` frames over `seconds` of wall time is stuck: the frames' watch at the runner's speed, the wall
/// time's at any speed (two frames at least, so one long frame, a load's, is not a stall).
pub(super) fn stuck_now(frames: u32, seconds: f64) -> bool {
    frames >= STUCK_FRAMES || (frames >= 2 && seconds >= STUCK_SECONDS)
}
/// Frames an act may go on without finishing, a battle or a timed scene, while the print still changes (a loop through maps or scripts).
/// P02.7 (BUG-e5afba09): the walk from Pallet Town to Vermilion City by the Underground Path took 31230 frames on one round and over 36000 on the next
/// (the repels and the clock's slower frames), so it was called a circle; the leg's clock (1500 s of wall time) is what ends a walk too long.
const CIRCLE_FRAMES: u32 = 72_000;
/// A battle past this many turns never ends by itself.
pub(super) const ENDLESS_TURNS: u32 = 150;
/// A frame longer than this, outside `SPIKE_GRACE` after a map change, is slow; one in which the game's own work was longer is a spike.
const SPIKE: Duration = Duration::from_millis(500);
const SPIKE_GRACE: Duration = Duration::from_secs(2);
/// The frame the walker asks for LOAD GAME (or NEW GAME) on (story_smoke::drive).
const START_FRAME: u32 = 30;
/// Frames after the last one with a picture in flight that are still the picture's: Bevy writes a capture in the `Update` after its
/// screenshot entity is gone (bevy_render 0.17.3 screenshot.rs: `trigger_screenshots` in Update, `clear_screenshots` in First).
const PICTURE_TAIL: u8 = 2;
const PROGRESS_EVERY: Duration = Duration::from_secs(2);
const LOG_TAIL: usize = 40;

const PROGRESS: &str = "story-progress.json";
const FAULT: &str = "story-fault.json";
const FAULT_STATE: &str = "story-fault-state.json";
const SPIKES: &str = "story-spikes.json";
const SLOW_FRAMES: &str = "story-slow-frames.json";
const PICTURE: &str = "story-stopped.png";

/// The walker's own wall time since the watcher last took it, in microseconds (`WalkerTime`, around `story_smoke::drive`).
static WALKER_US: AtomicU64 = AtomicU64::new(0);
/// The slowest timed game system since the watcher last took it (`note_system`, from `title_gate::system_time`).
static SLOWEST: Mutex<Option<(&'static str, f32)>> = Mutex::new(None);

/// Times the walker's own work (story_smoke::drive: its searches of the world for a way, the states it saves, the result it writes): held
/// for the whole of the walker's system, it adds the time when it drops.
pub(super) struct WalkerTime(Instant);
impl WalkerTime {
    pub(super) fn start() -> Self {
        WalkerTime(Instant::now())
    }
}
impl Drop for WalkerTime {
    fn drop(&mut self) {
        WALKER_US.fetch_add(self.0.elapsed().as_micros() as u64, Ordering::Relaxed);
    }
}

/// The slower of two timed systems.
fn slower(kept: Option<(&'static str, f32)>, name: &'static str, ms: f32) -> Option<(&'static str, f32)> {
    match kept {
        Some((_, worst)) if worst >= ms => kept,
        _ => Some((name, ms)),
    }
}

/// A timed game system ran for `ms` (every `presentation::Slow` and `letsgo_material::Timed` guard, through `title_gate::system_time`).
pub(super) fn note_system(name: &'static str, ms: f32) {
    let mut kept = SLOWEST.lock().unwrap_or_else(|e| e.into_inner());
    *kept = slower(*kept, name, ms);
}

/// What the panic hook needs: the run's folder, and the progress last written (the place the game stood in).
static HOOK_DIR: OnceLock<PathBuf> = OnceLock::new();
static LAST_PROGRESS: Mutex<String> = Mutex::new(String::new());

/// A file written whole, then renamed over the old one: a reader never sees half of it.
fn write_whole(path: &Path, text: &str) {
    let tmp = path.with_extension("json.tmp");
    if std::fs::write(&tmp, text).is_ok() {
        let _ = std::fs::rename(&tmp, path);
    }
}

/// The leg this run plays: the runner names it (FR3D_STORY_LEG), else the route's own table says which leg the beat belongs to.
fn named_leg() -> Option<String> {
    std::env::var("FR3D_STORY_LEG").ok().filter(|l| !l.is_empty())
}

/// The record of a fault, one JSON object (section 2 of the design): what the runner turns into a queue file.
#[allow(clippy::too_many_arguments)]
pub(super) fn fault_record(kind: &str, signature: &str, text: &str, leg: Option<&str>, beat: Option<&str>, act: &str, map: &str, cell: (i32, i32), frames: u32, log: &[String], progress: serde_json::Value, state_at: Option<&str>, picture: Option<&str>) -> serde_json::Value {
    let script_label = progress["script_label"].clone();
    serde_json::json!({
        "kind": kind,
        "signature": signature,
        "text": text,
        "leg": leg,
        "beat": beat,
        "act": act,
        "map": map,
        "cell": [cell.0, cell.1],
        "frames": frames,
        "state_at": state_at,
        "picture": picture,
        "log_tail": log.iter().rev().take(LOG_TAIL).rev().collect::<Vec<_>>(),
        "script_label": script_label,
        "progress": progress,
        "commit": crate::smoke_report::COMMIT,
        "at": std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64),
    })
}

/// The panic hook of a story-smoke run (main.rs): a panic writes its record before the game dies, with its message, its place, the backtrace
/// and the progress last written. The record of the first fault stands; a game ending for its graphics device (gpu_watch) is not a bug of the game.
pub(super) fn arm_panic_hook(dir: &Path) {
    let _ = HOOK_DIR.set(dir.to_path_buf());
    // An old run's record must never stand for this one's (the watcher's own startup removes it too, but a panic can come before that).
    let _ = std::fs::remove_file(dir.join(FAULT));
    let previous = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        on_panic(info);
        previous(info);
    }));
}

/// Whether the story hook writes a record for a panic. Not while the game ends for its graphics device (gpu_watch). Not for a panic that the
/// swap chain's guard catches either (gpu_surface::guarded_prepare_windows: it skips the frame or configures the surface again, and writes its
/// own [gpu] line), as main.rs's hook stays quiet for it. K11.4 on v0.20.5 (12-14): one frame's acquire Timeout was filed as a panic, while the
/// game skipped the frame and played on to the leg's clock.
fn hook_records(ending: bool, guarding: bool) -> bool {
    !ending && !guarding
}

fn on_panic(info: &std::panic::PanicHookInfo<'_>) {
    if !hook_records(super::gpu_watch::ending(), super::gpu_surface::guarding()) {
        return;
    }
    let Some(dir) = HOOK_DIR.get() else { return };
    if dir.join(FAULT).exists() {
        return;
    }
    let place = info.location().map_or_else(|| "unknown".to_string(), |l| format!("{}:{}", l.file().replace('\\', "/"), l.line()));
    let payload = info.payload();
    let message = payload.downcast_ref::<&str>().map(|s| s.to_string()).or_else(|| payload.downcast_ref::<String>().cloned()).unwrap_or_else(|| "a panic with no message".into());
    // The progress is read with try_lock: a panic inside its own write must not wait for itself.
    let progress = LAST_PROGRESS.try_lock().ok().and_then(|g| serde_json::from_str::<serde_json::Value>(&g).ok()).unwrap_or(serde_json::Value::Null);
    let map = progress["map"].as_str().unwrap_or("").to_string();
    let cell = (progress["cell"][0].as_i64().unwrap_or(0) as i32, progress["cell"][1].as_i64().unwrap_or(0) as i32);
    let mut record = fault_record(
        "panic",
        &format!("panic|{place}"),
        &message,
        named_leg().as_deref().or_else(|| progress["leg"].as_str()),
        progress["beat"].as_str(),
        progress["act_text"].as_str().unwrap_or(""),
        &map,
        cell,
        progress["frame"].as_u64().unwrap_or(0) as u32,
        &[],
        progress.clone(),
        None,
        progress["last_picture"].as_str(),
    );
    record["place"] = place.into();
    record["backtrace"] = std::backtrace::Backtrace::force_capture().to_string().into();
    write_whole(&dir.join(FAULT), &serde_json::to_string_pretty(&record).unwrap_or_default());
}

/// What the stuck check compares from one frame to the next.
#[derive(PartialEq, Eq, Clone)]
struct Print {
    /// What the running script waits on (field.waiting_on()): a script that moves on from one wait to the next is not still.
    waiting: String,
    map: String,
    cell: (i32, i32),
    line: String,
    label: String,
    turn: Option<u32>,
    act: usize,
    beat: usize,
}

#[derive(Resource)]
pub(super) struct StoryWatch {
    /// The run's folder; None when the story smoke is not on (the watcher then does nothing).
    dir: Option<PathBuf>,
    /// The legs' places in the chain: (leg, first beat, last beat).
    spans: Vec<(String, usize, usize)>,
    last_progress: Option<Instant>,
    reached_seen: usize,
    /// When the watcher's own work on the frame before ended, and the machine's CPU counts then: the next frame is measured from there.
    last_end: Option<Instant>,
    last_cost: Option<super::looks_smoke::Cost>,
    /// Frames still a picture's after the last one with a picture in flight (`picture_frame`).
    picture_tail: u8,
    /// The start: until LOAD GAME (or NEW GAME) is asked for and its place reports its scenery loaded (`start_is_over`).
    starting: bool,
    map: String,
    map_since: Instant,
    print: Option<Print>,
    print_frames: u32,
    /// When the print last changed (wall time): `stuck_now`'s seconds.
    print_since: Instant,
    /// The act and beat the circling check last saw, and the frames since either changed or a battle or a timed scene was on.
    circle_key: Option<(usize, usize)>,
    circle_frames: u32,
    /// The worst spike per map (by the game's own work in it) and the worst other slow frame per map (by its wall time): the measure and the row.
    spikes: HashMap<String, (f32, serde_json::Value)>,
    slow: HashMap<String, (f32, serde_json::Value)>,
}

impl StoryWatch {
    pub fn new(enabled: bool, dir: PathBuf) -> Self {
        let mut spans = Vec::new();
        if enabled {
            // An old run's files must never pass for this one's.
            for f in [PROGRESS, FAULT, FAULT_STATE, SPIKES, SLOW_FRAMES, PICTURE] {
                let _ = std::fs::remove_file(dir.join(f));
            }
            let chain = story_smoke::chain();
            let names: Vec<&str> = chain.iter().map(|b| b.name).collect();
            let route = story_route::route();
            match route.spans(&names) {
                Ok(found) => spans = found.iter().map(|s| (route.legs[s.leg].id.clone(), s.first, s.last)).collect(),
                Err(e) => eprintln!("[story-watch] the route does not fit the chain: {e}"),
            }
        }
        Self {
            dir: enabled.then_some(dir),
            spans,
            last_progress: None,
            reached_seen: 0,
            last_end: None,
            last_cost: None,
            picture_tail: 0,
            starting: true,
            map: String::new(),
            map_since: Instant::now(),
            print: None,
            print_frames: 0,
            print_since: Instant::now(),
            circle_key: None,
            circle_frames: 0,
            spikes: HashMap::new(),
            slow: HashMap::new(),
        }
    }

    fn leg_at(&self, chain_index: Option<usize>) -> Option<String> {
        named_leg().or_else(|| chain_index.and_then(|i| self.spans.iter().find(|(_, a, b)| (*a..=*b).contains(&i)).map(|(l, _, _)| l.clone())))
    }
}

/// The game's own state as the route's proofs read it.
struct Live<'a> {
    session: &'a persistence::Session,
    map: &'a str,
}
impl Facts for Live<'_> {
    fn flag(&self, number: u16) -> bool {
        self.session.state.events.flag_get(number)
    }
    fn var(&self, number: u16) -> Option<u16> {
        self.session.state.events.var_get(number).ok()
    }
    fn map(&self) -> &str {
        self.map
    }
}

/// A frame over `SPIKE`, outside the grace after a map change, as the watcher saw it.
#[derive(Clone, Copy, Debug)]
struct SlowFrame {
    /// Its wall time, from the end of the watcher's own work on the frame before (the watcher's files are not the game's work).
    wall_ms: f32,
    /// The walker's own time in it (`WalkerTime`).
    walker_ms: f32,
    /// A picture of the walker's was asked for, taken or written in it (`picture_frame`).
    pictures: bool,
    /// The start was not over (`start_is_over`).
    starting: bool,
    /// The slowest timed game system in it.
    slowest: Option<(&'static str, f32)>,
    /// The process's CPU time in it, every thread, when Windows gave it.
    cpu_ms: Option<f32>,
}

/// The game's own work in a frame: its slowest timed system, and no more than the process's CPU time in the frame (a system that waited
/// for the PC, the disk or memory paged out ran longer than it worked). With no CPU numbers, the system's time.
fn own_work(slowest: Option<(&'static str, f32)>, cpu_ms: Option<f32>) -> f32 {
    let system = slowest.map_or(0., |(_, ms)| ms);
    cpu_ms.map_or(system, |cpu| system.min(cpu))
}

/// A slow frame is a spike (Ok: the game's own work in it, ms) only when that work is over `SPIKE`. Not the game's (Err: why): the start;
/// a picture of the walker's; a frame the walker's own work made slow (the rest of it is not over the bar); the game's own work under the bar
/// (the PC's load, or work no timed system did: C13's to judge, never the walker's).
fn verdict(f: &SlowFrame) -> Result<f32, String> {
    let bar = SPIKE.as_secs_f32() * 1000.;
    if f.starting {
        return Err("the start: LOAD GAME (or NEW GAME) until its place reports the scenery loaded".into());
    }
    if f.pictures {
        return Err("a picture of the walker's was being asked for, taken or written".into());
    }
    if f.wall_ms - f.walker_ms <= bar {
        return Err(format!("the walker's own work (a search for a way, a state saved) took {:.0} ms of it", f.walker_ms));
    }
    let own = own_work(f.slowest, f.cpu_ms);
    if own > bar { Ok(own) } else { Err(format!("the game's own work in it was {own:.0} ms (its slowest timed system, no more than the process's CPU)")) }
}

/// The start is over once the walker has asked for LOAD GAME (or NEW GAME, frame `START_FRAME`; `input` does it that same frame) and the
/// place it brought reports its scenery loaded, or nothing of it waits (a scene file that failed is a fault of its own, never a wait).
/// `scenery` is the game's own signal (scenery_loaded.rs) as (its map, nothing waits); None where the game has none.
fn start_is_over(frames: u32, scenery: Option<(&str, bool)>, map: &str) -> bool {
    frames > START_FRAME && scenery.is_none_or(|(m, nothing_waits)| m == map && nothing_waits)
}

/// Whether this frame is a picture's (one is in flight now, or was within `PICTURE_TAIL` frames), and the tail left after it.
fn picture_frame(in_flight: bool, tail: u8) -> (bool, u8) {
    if in_flight { (true, PICTURE_TAIL) } else { (tail > 0, tail.saturating_sub(1)) }
}

/// A slow frame's row: where and when, its wall time, the game's own work in it (a spike's `own_ms`) or why it is not the game's (`why`),
/// and the numbers that decide it: the slowest timed game system, the process's CPU time, the PC's busy share, the walker's own time, and the
/// machine (the game's graphics memory and the game instances running: gpu_watch::memory_line).
fn slow_row(map: &str, frame: u32, cell: (i32, i32), beat: Option<&str>, f: &SlowFrame, busy: Option<f32>, verdict: &Result<f32, String>) -> serde_json::Value {
    let whole = |v: Option<f32>| v.map(|v| v.round() as u64);
    serde_json::json!({
        "map": map,
        "ms": f.wall_ms.round() as u64,
        "frame": frame,
        "cell": [cell.0, cell.1],
        "beat": beat,
        "own_ms": whole(verdict.as_ref().ok().copied()),
        "why": verdict.as_ref().err(),
        "slowest": f.slowest.map(|(name, _)| name),
        "slowest_ms": whole(f.slowest.map(|(_, ms)| ms)),
        "cpu_ms": whole(f.cpu_ms),
        "busy_pct": whole(busy),
        "walker_ms": f.walker_ms.round() as u64,
        "machine": super::gpu_watch::memory_line(),
    })
}

/// Keeps a map's worst row by `measure`; true when this one is kept (its file is then written again).
fn keep_worst(rows: &mut HashMap<String, (f32, serde_json::Value)>, map: &str, measure: f32, row: impl FnOnce() -> serde_json::Value) -> bool {
    if rows.get(map).is_some_and(|(worst, _)| *worst >= measure) {
        return false;
    }
    rows.insert(map.to_string(), (measure, row()));
    true
}

fn write_rows(path: &Path, rows: &HashMap<String, (f32, serde_json::Value)>) {
    let mut list: Vec<&serde_json::Value> = rows.values().map(|(_, r)| r).collect();
    list.sort_by_key(|r| r["map"].as_str().unwrap_or("").to_string());
    write_whole(path, &serde_json::to_string_pretty(&list).unwrap_or_default());
}

/// Every frame, after the story smoke has played it.
#[allow(clippy::too_many_arguments)]
pub(super) fn watch(
    mut c: Commands,
    mut w: ResMut<StoryWatch>,
    mut sm: ResMut<StorySmoke>,
    s: Res<Simulation>,
    session: Res<persistence::Session>,
    field: Res<field_screen::Field>,
    battle: Res<battle_screen::Screen>,
    evolution: Res<evolution_screen::Evolution>,
    hall: Res<hall_of_fame_screen::HallOfFameScreen>,
    (shots, scenery): (Query<(), Or<(With<crate::flat_check::PendingShot>, With<Screenshot>)>>, Option<Res<super::scenery_loaded::SceneryLoaded>>),
) {
    let Some(dir) = w.dir.clone() else { return };
    let now = Instant::now();
    let map = s.game.map.clone();
    let cell = (s.game.position.0, s.game.position.1);
    let turn = battle.active.then_some(battle.battle.turn);
    let label = field.script_label.clone();
    let chain_index = sm.chain_index();

    // A frame over 500 ms outside the two seconds after a map change: a spike when the game's own work in it was over 500 ms (story-spikes.json,
    // filed by the runner), else noted with why it is not the game's (story-slow-frames.json); the worst per map; the run plays on. The walker's
    // own time and the slowest timed game system are taken on every frame, so each counts in its own frame only.
    let walker_ms = WALKER_US.swap(0, Ordering::Relaxed) as f32 / 1000.;
    let slowest = SLOWEST.lock().unwrap_or_else(|e| e.into_inner()).take();
    let (pictures, tail) = picture_frame(!shots.is_empty(), w.picture_tail);
    w.picture_tail = tail;
    if w.starting && start_is_over(sm.frames(), scenery.as_deref().map(|l| (l.map.as_str(), l.waiting.is_empty())), &map) {
        w.starting = false;
    }
    if map != w.map {
        w.map = map.clone();
        w.map_since = now;
    }
    if let Some(before) = w.last_end {
        let took = now.duration_since(before);
        // The start-up's loading frames (before frame 30) are not the map's.
        if took > SPIKE && now.duration_since(w.map_since) > SPIKE_GRACE && sm.frames() >= START_FRAME {
            let (cpu_ms, busy) = match (w.last_cost, super::looks_smoke::read_cost()) {
                (Some(a), Some(b)) => {
                    let (cpu, busy) = super::looks_smoke::cost_between(a, b);
                    (Some(cpu), busy)
                }
                _ => (None, None),
            };
            let f = SlowFrame { wall_ms: took.as_secs_f32() * 1000., walker_ms, pictures, starting: w.starting, slowest, cpu_ms };
            let (frame, beat) = (sm.frames(), sm.beat_name());
            let found = verdict(&f);
            let row = || slow_row(&map, frame, cell, beat, &f, busy, &found);
            match found {
                Ok(own) if keep_worst(&mut w.spikes, &map, own, row) => write_rows(&dir.join(SPIKES), &w.spikes),
                Err(_) if keep_worst(&mut w.slow, &map, f.wall_ms, row) => write_rows(&dir.join(SLOW_FRAMES), &w.slow),
                _ => {}
            }
        }
    }

    // The progress file, every two seconds and whenever a beat has been reached.
    let progress = |sm: &StorySmoke, w: &StoryWatch| {
        serde_json::json!({
            "build": crate::smoke_report::COMMIT,
            "leg": w.leg_at(sm.chain_index()),
            "beat": sm.beat_name(),
            "chain_index": sm.chain_index(),
            "reached": sm.reached_count(),
            "act": sm.act_index(),
            "act_text": sm.act_text(),
            // The level the Train act in hand trains to (null in any other act): a leg the clock cuts plays on with it (FR3D_STORY_TRAIN_TO).
            "train_to": sm.train_to(),
            "frame": sm.frames(),
            "map": &map,
            "cell": [cell.0, cell.1],
            "last_line": sm.last_said(),
            "script_label": &label,
            "battle_turn": turn,
            "stuck_frames": w.print_frames,
            "spikes": w.spikes.len(),
            "last_picture": (sm.reached_count() > 0).then(|| format!("story-{:02}.png", sm.reached_count())),
        })
    };
    let beat_reached = sm.reached_count() != w.reached_seen;
    if sm.frames() > 0 && (beat_reached || w.last_progress.is_none_or(|t| now.duration_since(t) >= PROGRESS_EVERY)) {
        w.last_progress = Some(now);
        let text = serde_json::to_string_pretty(&progress(&sm, &w)).unwrap_or_default();
        write_whole(&dir.join(PROGRESS), &text);
        if let Ok(mut last) = LAST_PROGRESS.lock() {
            *last = text;
        }
    }

    // The proofs of a leg whose end beat has just been reached (FireRed's own flags and variables, read from the game's state).
    let mut found: Option<(&'static str, String, String, Option<String>, Option<String>)> = None;
    while w.reached_seen < sm.reached_count() {
        let name = sm.reached_name(w.reached_seen).unwrap_or("").to_string();
        w.reached_seen += 1;
        if found.is_some() || sm.faulted() {
            continue;
        }
        let Some(leg) = story_route::route().ending_at(&name) else { continue };
        let live = Live { session: &session, map: &map };
        let failed: Vec<(String, String)> = leg.proofs.iter().filter_map(|p| p.check(&live).err().map(|e| (p.label(), e))).collect();
        if let Some((first, _)) = failed.first() {
            let words = failed.iter().map(|(_, e)| e.as_str()).collect::<Vec<_>>().join("; ");
            found = Some(("flag-not-set", format!("flag-not-set|{first}"), format!("leg {} ended at {name:?} and the game's state does not hold its proof: {words}", leg.id), Some(leg.id.clone()), Some(name)));
        }
    }

    if found.is_none() && !sm.faulted() && !sm.finishing() && sm.frames() >= 30 {
        let held_by = |act: String| if label.is_empty() { act } else { label.clone() };
        // A script that failed.
        if !session.error.is_empty() {
            // The signature holds the error's first words, up to the first number (a cell or a count would make every report a new bug).
            let first: Vec<&str> = session.error.split_whitespace().take_while(|w| !w.chars().any(|c| c.is_ascii_digit())).take(8).collect();
            found = Some(("script-error", format!("script-error|{map}|{}", held_by(first.join(" "))), session.error.clone(), None, None));
        }
        // A battle that never ends.
        if found.is_none() && battle.active && battle.battle.turn > ENDLESS_TURNS {
            let foe = &battle.battle.mons[1];
            let who = battle.trainer_pic.clone().unwrap_or_else(|| foe.name.clone());
            found = Some((
                "battle-endless",
                format!("battle-endless|{map}|{who}"),
                format!("the battle on {map} against {who} is at turn {}: {} Lv{} hp {}/{}, foe {} Lv{} hp {}/{}, last line {:?}", battle.battle.turn, battle.battle.mons[0].name, battle.battle.mons[0].level, battle.battle.mons[0].hp, battle.battle.mons[0].stats[0], foe.name, foe.level, foe.hp, foe.stats[0], battle.battle.log.last()),
                None,
                None,
            ));
        }
        // After a map change or a load, a player standing where nobody can walk (the water his Pokemon carries him on is his to stand on).
        if found.is_none() && w.print.as_ref().is_none_or(|p| p.map != map) {
            let m = s.world.map(&map);
            // The game's own arrival rule only steps off doors and stairs: a warp's cell the player arrives on (a Safari Zone crossing, the
            // League's ways in) is one he is on by design, and a door that leads nowhere is caught by `stuck`.
            let on_warp = m.warps.iter().any(|x| x.at == s.game.position) || m.dynamic_warps.contains(&s.game.position);
            if !on_warp && !m.terrain_walkable(s.game.position) && !firered_native_prototype::surfable_behavior(m.behavior(s.game.position)) {
                found = Some(("warp-unwalkable", format!("warp-unwalkable|{map}|{},{}", cell.0, cell.1), format!("the player arrived on {map} at {cell:?}, a cell the game's own rule does not let anyone walk on (behavior {:#x}, collision {})", m.behavior(s.game.position), (m.cell(s.game.position) >> 10) & 3), None, None));
            }
        }
        // Nothing changing for 7200 frames.
        let print = Print { waiting: field.waiting_on(), map: map.clone(), cell, line: sm.last_said().to_string(), label: label.clone(), turn, act: sm.act_index(), beat: sm.reached_count() };
        // Timed scenes hold the whole print still on purpose (an evolution is 4500 frames, a hatching and the Hall of Fame's record as
        // long): while one is on screen nothing counts as idle.
        let timed = evolution.run.is_some() || evolution.hatch.is_some() || !evolution.queue.is_empty() || hall.open;
        if timed {
            w.print = Some(print);
            (w.print_frames, w.print_since) = (0, Instant::now());
        } else if w.print.as_ref() == Some(&print) {
            w.print_frames += 1;
        } else {
            w.print = Some(print);
            (w.print_frames, w.print_since) = (0, Instant::now());
        }
        // Going in circles: the print keeps changing (a script walks the player back, a map is left and entered again) but the act and the beat
        // do not move on. Battles and timed scenes are the run's work and start the count again.
        let key = (sm.act_index(), sm.reached_count());
        if timed || battle.active || w.circle_key != Some(key) {
            w.circle_key = Some(key);
            w.circle_frames = 0;
        } else {
            w.circle_frames += 1;
        }
        if found.is_none() && w.circle_frames >= CIRCLE_FRAMES {
            let act = sm.act_text();
            found = Some((
                "stuck",
                format!("stuck|circling|{act}"),
                format!(
                    "going in circles: act {} of {} ({act}) has not finished in {CIRCLE_FRAMES} frames with no battle; now map {map} {cell:?}, script [{label}], last line {:?}",
                    sm.act_index() + 1,
                    sm.acts_in_beat(),
                    sm.last_said()
                ),
                None,
                None,
            ));
        }
        // The wall time counts only while the walker is on its own (no battle, no script): a battle's turn or a scene moves on by frames,
        // and at 16 frames a second one turn outlasted 45 s (K20.4 on e2a8ebf, BUG-52f2e75f, LORELEI's first turn). A walker that searches
        // for a way, the stall the seconds are for, runs neither.
        if battle.active || field.active() {
            w.print_since = Instant::now();
        }
        let still_seconds = w.print_since.elapsed().as_secs_f64();
        if found.is_none() && stuck_now(w.print_frames, still_seconds) {
            let (act, acts) = (sm.act_text(), sm.acts_in_beat());
            found = Some((
                "stuck",
                format!("stuck|{map}|{}", held_by(act.clone())),
                format!(
                    "nothing changed in {} frames ({still_seconds:.0} s): map {map} {cell:?}, act {} of {acts} ({act}), script running {} [{label}], locked {}, battle {}, last line {:?}",
                    w.print_frames,
                    sm.act_index() + 1,
                    field.active(),
                    s.game.script_locked,
                    battle.active,
                    sm.last_said()
                ),
                None,
                None,
            ));
        }
    }

    // The record, at once, with the picture and the state the game stands in; the story smoke ends the run (`raise`).
    let from_smoke = sm.take_fault();
    let fault = match (found, from_smoke) {
        (Some((kind, signature, text, leg, beat)), _) => {
            sm.raise(kind, signature.clone(), text.clone(), false);
            Some((kind, signature, text, leg, beat, false))
        }
        (None, Some(f)) => Some((f.kind, f.signature, f.text, None, None, f.picture)),
        (None, None) => None,
    };
    if let Some((kind, signature, text, leg, beat, picture_asked)) = fault {
        // `raise` kept the fault it was given for the next frame; this frame writes it, so it is dropped (one record per fault).
        let _ = sm.take_fault();
        if !picture_asked {
            crate::flat_check::shoot(&mut c, dir.join(PICTURE));
        }
        let state_at = match session.snapshot(&s.game) {
            Ok(bytes) => std::fs::write(dir.join(FAULT_STATE), bytes).ok().map(|()| FAULT_STATE),
            Err(_) => None,
        };
        let record = fault_record(
            kind,
            &signature,
            &text,
            leg.or_else(|| w.leg_at(chain_index)).as_deref(),
            beat.as_deref().or_else(|| sm.beat_name()),
            &sm.act_text(),
            &map,
            cell,
            sm.frames(),
            &sm.log_tail(LOG_TAIL),
            progress(&sm, &w),
            state_at,
            Some(PICTURE),
        );
        // The first fault of the run is the one on record (a panic on another thread may have written its own already).
        if !dir.join(FAULT).exists() {
            write_whole(&dir.join(FAULT), &serde_json::to_string_pretty(&record).unwrap_or_default());
        }
        eprintln!("[story-watch] FAULT {kind}: {text}");
    }
    // The next frame is measured from here, with the machine's CPU counts read now: the watcher's own work (its files, a record) is not the game's.
    w.last_end = Some(Instant::now());
    w.last_cost = super::looks_smoke::read_cost();
}

#[cfg(test)]
mod tests {
    /// P02.7 (BUG-e5afba09): a long walk is no circle: Pallet to Vermilion took 31230 frames on one round and over 36000 on another.
    #[test]
    fn the_circle_watch_outlasts_the_walk_from_pallet_town_to_vermilion_city() {
        assert!(super::CIRCLE_FRAMES >= 2 * 31_230);
    }

    /// Audit 12-16: a walker searching for a way ran at 2 to 16 frames a second, and the 7200-frame watch outlasted the 840 s clock.
    /// Nothing changing for 45 s of wall time is stuck at any speed; at the runner's 240 frames a second the frames' watch comes first.
    #[test]
    fn a_still_run_is_stuck_after_45_seconds_of_wall_time_at_any_frame_rate() {
        use super::{STUCK_FRAMES, stuck_now};
        assert!(stuck_now(45 * 4, 45.0), "4 frames a second for 45 s");
        assert!(!stuck_now(44 * 16, 44.0), "16 frames a second, 44 s: not yet");
        assert!(stuck_now(STUCK_FRAMES, 30.0), "240 frames a second: 7200 frames in 30 s");
        assert!(!stuck_now(1, 60.0), "one long frame (a load) is no stall");
    }

    use super::*;

    /// A record carries what the runner needs to make a queue file (design section 2): the kind, the signature, the leg, the beat, the last 40
    /// lines of the log, the build.
    #[test]
    fn a_fault_record_holds_what_the_queue_file_is_made_from() {
        let log: Vec<String> = (0..100).map(|i| format!("line {i}")).collect();
        let r = fault_record("stuck", "stuck|map|label", "words", Some("K08"), Some("beat"), "Go(\"x\", None)", "map", (3, 4), 77, &log, serde_json::json!({ "frame": 77 }), Some(FAULT_STATE), Some(PICTURE));
        assert_eq!((r["kind"].as_str(), r["signature"].as_str(), r["leg"].as_str(), r["cell"][1].as_i64()), (Some("stuck"), Some("stuck|map|label"), Some("K08"), Some(4)));
        let tail = r["log_tail"].as_array().unwrap();
        assert_eq!((tail.len(), tail[0].as_str(), tail[39].as_str()), (40, Some("line 60"), Some("line 99")));
        assert_eq!(r["commit"].as_str(), Some(crate::smoke_report::COMMIT));
        assert!(r["state_at"].is_string() && r["picture"].is_string());
    }

    /// A panic the swap chain's guard catches is no fault of the run (K11.4 on v0.20.5): the guard skips the frame and the game plays on.
    #[test]
    fn a_panic_the_swap_chain_guard_catches_is_no_fault() {
        assert!(hook_records(false, false), "a panic of the game is recorded");
        assert!(!hook_records(false, true), "the guard's caught acquire is not");
        assert!(!hook_records(true, false), "nor a panic while the game ends for its device");
    }

    fn slow(wall_ms: f32, slowest: Option<(&'static str, f32)>, cpu_ms: Option<f32>) -> SlowFrame {
        SlowFrame { wall_ms, walker_ms: 0., pictures: false, starting: false, slowest, cpu_ms }
    }

    /// T1 (reports/bug-triage-2026-12-14.md): a slow frame is filed only for the game's own work in it, its slowest timed system no more
    /// than the process's CPU, over 500 ms. The frames of the queue's spike records were the PC's (16.5 s with no system over 400 ms), the
    /// walker's (a beat's state saved, a search for a way), a picture's, or the start's (frames 30 to 171 after LOAD GAME).
    #[test]
    fn a_slow_frame_is_a_spike_only_for_the_games_own_work_in_it() {
        // The PC's: BUG-ae4e58aa's 16,553 ms frame with no game system slow.
        assert!(verdict(&slow(16_553., Some(("rebuild", 12.)), Some(94.))).is_err_and(|why| why.contains("the game's own work in it was 12 ms")));
        // No timed system ran in it at all, whatever the CPU: never the walker's to judge (C13's).
        assert!(verdict(&slow(3_000., None, Some(2_900.))).is_err());
        // K05.5's letsgo_swap of 4,502 ms in a battle, worked through: a spike, the game's own work no more than the CPU it had.
        assert_eq!(verdict(&slow(4_600., Some(("letsgo_swap", 4_502.)), Some(4_480.))), Ok(4_480.));
        // The same system waiting for the PC (memory paged out, the disk, other games): its 4.5 s held 140 ms of work.
        assert!(verdict(&slow(4_600., Some(("letsgo_swap", 4_502.)), Some(140.))).is_err_and(|why| why.contains("140 ms")));
        // No CPU numbers (not Windows): the system's own time.
        assert_eq!(verdict(&slow(1_000., Some(("build_ahead_scenery", 900.)), None)), Ok(900.));
        // The bar itself is not over it.
        assert!(verdict(&slow(900., Some(("rebuild", 500.)), Some(600.))).is_err());
        // The walker's own work: a state saved and a search for a way made this frame slow; the rest of it is under the bar.
        let walker = SlowFrame { walker_ms: 2_700., ..slow(3_100., Some(("rebuild", 2.)), Some(2_650.)) };
        assert!(verdict(&walker).is_err_and(|why| why.contains("the walker's own work") && why.contains("2700 ms")));
        // ... but a frame the walker does not explain is judged on the game's own work in it.
        let beside = SlowFrame { walker_ms: 300., ..slow(3_000., Some(("build_ahead_scenery", 1_429.)), Some(1_700.)) };
        assert_eq!(verdict(&beside), Ok(1_429.));
        // A picture of the walker's in flight, and the start, are never spikes, whatever the game did.
        assert!(verdict(&SlowFrame { pictures: true, ..slow(5_000., Some(("rebuild", 4_000.)), Some(4_000.)) }).is_err_and(|why| why.contains("picture")));
        assert!(verdict(&SlowFrame { starting: true, ..slow(5_000., Some(("rebuild", 4_000.)), Some(4_000.)) }).is_err_and(|why| why.contains("LOAD GAME")));
    }

    /// The slowest timed system of a frame is the longest one noted since the watcher last took it.
    #[test]
    fn the_slowest_system_is_the_longest_noted() {
        let mut kept = None;
        for (name, ms) in [("keep_scenes", 4.), ("rebuild", 310.), ("letsgo_images", 12.), ("letsgo_swap", 310.)] {
            kept = slower(kept, name, ms);
        }
        assert_eq!(kept, Some(("rebuild", 310.)), "the first of two equal times stays");
        assert_eq!(slower(kept, "build_ahead_scenery", 1_429.), Some(("build_ahead_scenery", 1_429.)));
    }

    /// The start lasts from the run's first frame through LOAD GAME (frame 30) until the place it brought reports its scenery loaded: a load
    /// that holds the frame count still keeps it on, and the title's scenery (before the load) or another map's does not end it.
    #[test]
    fn the_start_is_over_only_once_the_loaded_place_reports_its_scenery() {
        assert!(!start_is_over(29, Some(("pallet_town", true)), "pallet_town"), "the title's scenery, before LOAD GAME");
        assert!(!start_is_over(START_FRAME, Some(("pallet_town", true)), "pallet_town"), "the frame LOAD GAME is asked for");
        assert!(!start_is_over(40, Some(("pewter_gym", false)), "pewter_gym"), "the scenery still waits");
        assert!(!start_is_over(40, Some(("pallet_town", true)), "pewter_gym"), "the verdict is another map's");
        assert!(start_is_over(40, Some(("pewter_gym", true)), "pewter_gym"));
        assert!(start_is_over(31, None, "pewter_gym"), "a game with no scenery signal starts at once");
    }

    /// A picture is the walker's while it is asked for or taken, and for two frames after (Bevy writes the capture in the Update after its
    /// screenshot entity is gone).
    #[test]
    fn a_pictures_frames_run_until_two_after_it_is_gone() {
        let mut tail = 0;
        let mut seen = Vec::new();
        for in_flight in [false, true, true, false, false, false, false] {
            let (picture, left) = picture_frame(in_flight, tail);
            tail = left;
            seen.push(picture);
        }
        assert_eq!(seen, [false, true, true, true, true, false, false]);
    }

    /// The row the runner files a spike from (tools/playtest.ps1 Get-SpikeList) and the noted row: the place, the wall time, the game's own
    /// work or why it is not the game's, and the numbers both are read from.
    #[test]
    fn a_slow_frames_row_carries_the_numbers_it_is_judged_by() {
        let f = SlowFrame { walker_ms: 3.4, ..slow(4_600.4, Some(("letsgo_swap", 4_502.2)), Some(4_480.)) };
        let r = slow_row("route25", 1234, (10, 7), Some("bill"), &f, Some(37.6), &verdict(&f));
        assert_eq!((r["map"].as_str(), r["ms"].as_u64(), r["frame"].as_u64(), r["cell"][0].as_i64(), r["beat"].as_str()), (Some("route25"), Some(4600), Some(1234), Some(10), Some("bill")));
        assert_eq!((r["own_ms"].as_u64(), r["slowest"].as_str(), r["slowest_ms"].as_u64(), r["cpu_ms"].as_u64(), r["busy_pct"].as_u64(), r["walker_ms"].as_u64()), (Some(4480), Some("letsgo_swap"), Some(4502), Some(4480), Some(38), Some(3)));
        assert!(r["why"].is_null() && r["machine"].as_str().is_some_and(|m| m.contains("game instances running")));
        let pc = slow(16_553., None, Some(94.));
        let r = slow_row("route3", 9, (0, 0), None, &pc, None, &verdict(&pc));
        assert!(r["own_ms"].is_null() && r["why"].as_str().is_some_and(|w| w.contains("0 ms")) && r["slowest"].is_null() && r["busy_pct"].is_null());
        // The worst per map: a lighter frame on the same map keeps the row; a heavier one replaces it.
        let mut rows = HashMap::new();
        assert!(keep_worst(&mut rows, "route25", 900., || serde_json::json!({ "map": "route25", "n": 1 })));
        assert!(!keep_worst(&mut rows, "route25", 600., || serde_json::json!({ "map": "route25", "n": 2 })));
        assert!(keep_worst(&mut rows, "route25", 1_200., || serde_json::json!({ "map": "route25", "n": 3 })));
        assert_eq!(rows["route25"].1["n"].as_u64(), Some(3));
    }
}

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
//! - `story-spikes.json`: a frame over 500 ms outside the two seconds after a map change is only noted (the worst per map); the run plays on.
//!
//! Faults found by the game itself only; a game that ended with no result at all, or was killed, is the runner's to record (`game-died`).
use super::story_route::{self, Facts};
use super::story_smoke::{self, StorySmoke};
use super::{Simulation, battle_screen, evolution_screen, field_screen, hall_of_fame_screen, persistence};
use bevy::prelude::*;
use bevy::render::view::screenshot::{Screenshot, save_to_disk};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

/// Frames with nothing changing after which a run is stuck (30 seconds at the runner's 240 frames a second).
pub(super) const STUCK_FRAMES: u32 = 7200;
/// Frames an act may go on without finishing, a battle or a timed scene, while the print still changes (a loop through maps or scripts).
const CIRCLE_FRAMES: u32 = 36_000;
/// A battle past this many turns never ends by itself.
pub(super) const ENDLESS_TURNS: u32 = 150;
/// A frame longer than this, outside `SPIKE_GRACE` after a map change, is a spike.
const SPIKE: Duration = Duration::from_millis(500);
const SPIKE_GRACE: Duration = Duration::from_secs(2);
const PROGRESS_EVERY: Duration = Duration::from_secs(2);
const LOG_TAIL: usize = 40;

const PROGRESS: &str = "story-progress.json";
const FAULT: &str = "story-fault.json";
const FAULT_STATE: &str = "story-fault-state.json";
const SPIKES: &str = "story-spikes.json";
const PICTURE: &str = "story-stopped.png";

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

fn on_panic(info: &std::panic::PanicHookInfo<'_>) {
    if super::gpu_watch::ending() {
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
    last_frame: Option<Instant>,
    map: String,
    map_since: Instant,
    print: Option<Print>,
    print_frames: u32,
    /// The act and beat the circling check last saw, and the frames since either changed or a battle or a timed scene was on.
    circle_key: Option<(usize, usize)>,
    circle_frames: u32,
    /// The worst frame per map: milliseconds and the frame it was.
    spikes: HashMap<String, (u128, u32, (i32, i32), Option<String>)>,
}

impl StoryWatch {
    pub fn new(enabled: bool, dir: PathBuf) -> Self {
        let mut spans = Vec::new();
        if enabled {
            // An old run's files must never pass for this one's.
            for f in [PROGRESS, FAULT, FAULT_STATE, SPIKES, PICTURE] {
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
        Self { dir: enabled.then_some(dir), spans, last_progress: None, reached_seen: 0, last_frame: None, map: String::new(), map_since: Instant::now(), print: None, print_frames: 0, circle_key: None, circle_frames: 0, spikes: HashMap::new() }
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
) {
    let Some(dir) = w.dir.clone() else { return };
    let now = Instant::now();
    let map = s.game.map.clone();
    let cell = (s.game.position.0, s.game.position.1);
    let turn = battle.active.then_some(battle.battle.turn);
    let label = field.script_label.clone();
    let chain_index = sm.chain_index();

    // A frame over 500 ms outside the two seconds after a map change: noted, the worst per map, the run plays on.
    if map != w.map {
        w.map = map.clone();
        w.map_since = now;
    }
    if let Some(before) = w.last_frame.replace(now) {
        let took = now.duration_since(before);
        // The start-up's loading frames (before frame 30) are not the map's.
        if took > SPIKE && now.duration_since(w.map_since) > SPIKE_GRACE && sm.frames() >= 30 {
            let ms = took.as_millis();
            let frame = sm.frames();
            if w.spikes.get(&map).is_none_or(|(worst, ..)| ms > *worst) {
                w.spikes.insert(map.clone(), (ms, frame, cell, sm.beat_name().map(str::to_string)));
                let mut rows: Vec<_> = w.spikes.iter().map(|(m, (ms, f, c, b))| serde_json::json!({ "map": m, "ms": *ms as u64, "frame": f, "cell": [c.0, c.1], "beat": b })).collect();
                rows.sort_by_key(|r| r["map"].as_str().unwrap_or("").to_string());
                write_whole(&dir.join(SPIKES), &serde_json::to_string_pretty(&rows).unwrap_or_default());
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
            w.print_frames = 0;
        } else if w.print.as_ref() == Some(&print) {
            w.print_frames += 1;
        } else {
            w.print = Some(print);
            w.print_frames = 0;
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
        if found.is_none() && w.print_frames >= STUCK_FRAMES {
            let (act, acts) = (sm.act_text(), sm.acts_in_beat());
            found = Some((
                "stuck",
                format!("stuck|{map}|{}", held_by(act.clone())),
                format!(
                    "nothing changed in {STUCK_FRAMES} frames: map {map} {cell:?}, act {} of {acts} ({act}), script running {} [{label}], locked {}, battle {}, last line {:?}",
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
}

#[cfg(test)]
mod tests {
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
}

//! `--long-run <dir> [--long-minutes N] [--long-idle] [--long-seed N]` (row idle-and-long-run-proof, design/TESTS-idle-whole-game-run.md),
//! hidden and silent: the stability of the game over time.
//! - the loop (default 120 minutes): a Story game with a strong lead walks a loop through at least 40 maps (the maps are planned from the
//!   world's own connections and doors, each reachable by `route`, none listed by hand), fights every battle it meets, opens the START menu
//!   every 5 minutes, and every 10 minutes saves the game and loads that save again, as a player does;
//! - the idle run (`--long-idle`, 60 minutes by the row): the player stands in Pallet Town and presses nothing.
//! Nothing played is lost (IR-3, IR-8): everything is written the moment it is known into `<dir>`:
//!   `long-run-progress.json`   written whole and renamed over the old file every 2 seconds and at the end: the command that started the run
//!                              (the line that plays it again with its seed), the seconds played, the map and cell, the maps walked, the
//!                              battles, menus, saves and loads, and `ended` ("done" only when the run reached its minutes);
//!   `long-run-memory.csv`      one row a minute: the working set and the private bytes of the game in MB;
//!   `long-run-slow-frames.csv` every frame over 250 ms: when, how long, the map, the seconds since the player entered it, and whether the game was changing map;
//!   `saves\`                   the run's own saves folder; `crash-log.txt` (a panic's entry, crash_log.rs, pointed here by main.rs).
//! The verdict (`judge`) is made from those files alone by `report_dir`, which the run calls when it ends and `--long-run-report <dir>`
//! calls on a run that died (a crash, a kill, a pushed-aside run: IR-8): `reports/long-run-1.0.0.txt` and `long-run-result.json`.
//! The pass rules are the row's: no crash, no softlock line, the memory at the end within 10 percent of the memory at minute 10, no frame over
//! 250 ms after the first minute on a map except while the game changes map (its own load, field entry or fade), the minutes asked played, and for the loop at least 40 maps
//! walked and a save and a load for every full 10 minutes.
use super::{Preferences, Simulation, battle_screen, field_screen, files, model_probe, persistence, start_menu, story_smoke};
use bevy::prelude::*;
use firered_native_prototype::route::{At, route};
use firered_native_prototype::{Cell, World};
use std::collections::BTreeSet;
use std::io::Write;
use std::path::{Path, PathBuf};

pub const MIN_MAPS: usize = 40;
/// Maps planned past the least, so a map the walk cannot reach on the day (a person in the way) does not take the loop under it.
const PLAN_MARGIN: usize = 8;
const START_MAP: &str = "pallet";
const SAVE_EVERY_S: f64 = 600.;
const MENU_EVERY_S: f64 = 300.;
const SAMPLE_EVERY_S: f64 = 60.;
const PROGRESS_EVERY_S: f64 = 2.;
/// A frame over this is slow (the row: no frame over 250 ms).
pub const SLOW_MS: f64 = 250.;
/// Frames in the first minute after entering a map, and frames while the game changes map, are not judged (the row, per map).
pub const FIRST_MINUTE_S: f64 = 60.;
/// The memory at the end must be within this share of the memory at minute 10.
pub const GROWTH_LIMIT: f64 = 0.10;
pub const BASELINE_MINUTE: u64 = 10;
pub const DEFAULT_SEED: u32 = 20_261_210;
const LEAD: (&str, u8) = ("SPECIES_VENUSAUR", 50);

// ---------------------------------------------------------------- the plan

/// The maps of the loop, in the order they are walked: a depth-first walk of the world's connections and doors from Pallet Town, keeping only
/// the maps `route` reaches from Pallet Town's spawn, at least `min` of them (and a few more), then back to Pallet Town. An error names how
/// many the world gave.
pub fn plan_loop(w: &World, start: &str, min: usize) -> Result<Vec<String>, String> {
    let at = |id: &str| {
        let m = w.maps.iter().find(|m| m.id == id).ok_or(format!("no map {id}"))?;
        Ok::<At, String>(At { map: id.to_string(), cell: m.spawn, elevation: m.elevation(m.spawn) })
    };
    let from = at(start)?;
    let mut seen: BTreeSet<String> = BTreeSet::new();
    let mut order: Vec<String> = Vec::new();
    let mut stack = vec![start.to_string()];
    while let Some(id) = stack.pop() {
        if !seen.insert(id.clone()) {
            continue;
        }
        let Some(m) = w.maps.iter().find(|m| m.id == id) else { continue };
        if id != start && route(w, &from, &id, None).is_none() {
            continue;
        }
        order.push(id.clone());
        if order.len() >= min + PLAN_MARGIN {
            break;
        }
        let next: Vec<String> = m.connections.iter().map(|c| c.map.clone()).chain(m.warps.iter().map(|x| x.map.clone())).collect();
        for n in next.into_iter().rev() {
            if !seen.contains(&n) {
                stack.push(n);
            }
        }
    }
    if order.len() < min {
        return Err(format!("the world gives {} maps reachable from {start}, the loop needs {min}", order.len()));
    }
    order.push(start.to_string());
    Ok(order)
}

// ---------------------------------------------------------------- the files

fn write_whole(path: &Path, text: &str) -> Result<(), String> {
    let tmp = path.with_extension("tmp");
    std::fs::write(&tmp, text).map_err(|e| format!("{}: {e}", tmp.display()))?;
    std::fs::rename(&tmp, path).map_err(|e| format!("{} -> {}: {e}", tmp.display(), path.display()))
}

fn append(path: &Path, line: &str) -> Result<(), String> {
    let mut f = std::fs::OpenOptions::new().create(true).append(true).open(path).map_err(|e| format!("{}: {e}", path.display()))?;
    writeln!(f, "{line}").map_err(|e| format!("{}: {e}", path.display()))
}

const MEMORY_HEADER: &str = "minute,seconds,working_mb,private_mb,map";
const SLOW_HEADER: &str = "seconds,ms,map,map_seconds,changing";

// ---------------------------------------------------------------- the verdict

#[derive(Clone, Debug, PartialEq)]
pub struct Sample {
    pub minute: u64,
    pub working_mb: f64,
    pub private_mb: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Slow {
    pub seconds: f64,
    pub ms: f64,
    pub map: String,
    /// Seconds since the player entered this map.
    pub map_seconds: f64,
    /// The game was changing map in this frame (its own load, its field entry or a fade was under way).
    pub changing: bool,
}

/// What a run left on disk, read back.
#[derive(Clone, Debug, Default)]
pub struct Facts {
    pub idle: bool,
    pub target_minutes: u64,
    pub played_seconds: f64,
    /// The progress file says "done".
    pub finished: bool,
    /// How the run ended when it was not "done": the progress file's `ended` ("fault: ..." where the run stopped on its own fault).
    pub ended: Option<String>,
    pub samples: Vec<Sample>,
    pub slow: Vec<Slow>,
    pub maps: BTreeSet<String>,
    pub saves: u32,
    pub loads: u32,
    pub battles: u32,
    pub menus: u32,
    pub crash: Option<String>,
    pub softlocks: Vec<String>,
    /// Where the run last was and the leg it walked (the progress file), and the legs it skipped.
    pub last: String,
    pub skipped: Vec<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Verdict {
    pub passed: bool,
    pub failures: Vec<String>,
}

pub fn verdict(f: &Facts) -> Verdict {
    let mut bad: Vec<String> = Vec::new();
    let minutes = f.played_seconds / 60.;
    if let Some(c) = &f.crash {
        bad.push(format!("crash: {c}"));
    }
    for l in &f.softlocks {
        bad.push(format!("softlock: {l}"));
    }
    if !f.finished {
        match &f.ended {
            Some(e) => bad.push(format!("the run ended at {minutes:.1} of {} minutes on its own {e}", f.target_minutes)),
            None => bad.push(format!("the run ended at {minutes:.1} of {} minutes without finishing (a crash, a kill or a fault ended it)", f.target_minutes)),
        }
    }
    let expected = (f.played_seconds / SAMPLE_EVERY_S).floor() as usize;
    if f.samples.len() < expected {
        bad.push(format!("memory was not recorded every minute: {} rows for {expected} full minutes", f.samples.len()));
    }
    match (f.samples.iter().find(|s| s.minute == BASELINE_MINUTE), f.samples.last()) {
        (Some(base), Some(last)) if last.minute > BASELINE_MINUTE => {
            let change = (last.working_mb - base.working_mb) / base.working_mb;
            if change.abs() > GROWTH_LIMIT {
                bad.push(format!(
                    "memory at minute {} is {:.0} MB, {:+.1} percent from the {:.0} MB at minute {BASELINE_MINUTE} (the limit is {:.0} percent)",
                    last.minute,
                    last.working_mb,
                    change * 100.,
                    base.working_mb,
                    GROWTH_LIMIT * 100.
                ));
            }
        }
        (Some(_), _) => bad.push(format!("no memory row after minute {BASELINE_MINUTE}")),
        (None, _) => bad.push(format!("no memory row at minute {BASELINE_MINUTE}")),
    }
    let judged: Vec<&Slow> = f.slow.iter().filter(|s| s.map_seconds >= FIRST_MINUTE_S && !s.changing).collect();
    for s in &judged {
        bad.push(format!("frame of {:.0} ms at {:.1} minutes on {} ({:.0} s after entering it)", s.ms, s.seconds / 60., s.map, s.map_seconds));
    }
    if !f.idle {
        if f.maps.len() < MIN_MAPS {
            bad.push(format!("the loop walked {} maps, {MIN_MAPS} are wanted", f.maps.len()));
        }
        let full = (f.played_seconds / SAVE_EVERY_S).floor() as u32;
        if f.saves < full {
            bad.push(format!("{} saves in {full} full 10 minutes", f.saves));
        }
        if f.loads < full {
            bad.push(format!("{} loads in {full} full 10 minutes", f.loads));
        }
    }
    Verdict { passed: bad.is_empty(), failures: bad }
}

/// The text of reports/long-run-1.0.0.txt: the numbers in minutes and MB.
pub fn report(f: &Facts, v: &Verdict, command: &str) -> String {
    let mut t = String::new();
    t.push_str(&format!("long run {}: {}\n", if f.idle { "idle in Pallet Town" } else { "loop" }, if v.passed { "PASS" } else { "FAIL" }));
    t.push_str(&format!("played {:.1} of {} minutes ({})\n", f.played_seconds / 60., f.target_minutes, if f.finished { "finished" } else { "NOT finished" }));
    if let (Some(base), Some(last)) = (f.samples.iter().find(|s| s.minute == BASELINE_MINUTE), f.samples.last()) {
        t.push_str(&format!(
            "memory: {:.0} MB at minute {BASELINE_MINUTE}, {:.0} MB at minute {} (private {:.0} MB), the most {:.0} MB\n",
            base.working_mb,
            last.working_mb,
            last.minute,
            last.private_mb,
            f.samples.iter().map(|s| s.working_mb).fold(0., f64::max)
        ));
    } else {
        t.push_str("memory: no value at minute 10 or no row after it\n");
    }
    t.push_str(&format!("last seen: {}
", f.last));
    for k in &f.skipped {
        t.push_str(&format!("skipped leg {k}
"));
    }
    t.push_str(&format!("maps walked {}, battles {}, menus {}, saves {}, loads {}\n", f.maps.len(), f.battles, f.menus, f.saves, f.loads));
    let over = f.slow.iter().filter(|s| s.map_seconds >= FIRST_MINUTE_S && !s.changing).count();
    t.push_str(&format!("frames over {SLOW_MS:.0} ms: {} in all, {over} judged (after the first minute on a map, and not while the game changes map)\n", f.slow.len()));
    for line in &v.failures {
        t.push_str(&format!("FAIL {line}\n"));
    }
    t.push_str(&format!("to see it again: {command}\n"));
    t
}

fn number(v: &serde_json::Value, key: &str) -> Result<f64, String> {
    v[key].as_f64().ok_or(format!("long-run-progress.json has no number {key}"))
}

fn csv_rows(path: &Path, header: &str) -> Result<Vec<Vec<String>>, String> {
    let text = match std::fs::read_to_string(path) {
        Ok(t) => t,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(e) => return Err(format!("{}: {e}", path.display())),
    };
    let mut lines = text.lines();
    match lines.next() {
        None => return Ok(Vec::new()),
        Some(h) if h == header => {}
        Some(h) => return Err(format!("{}: the first line is `{h}`, not `{header}`", path.display())),
    }
    Ok(lines.filter(|l| !l.is_empty()).map(|l| l.split(',').map(str::to_string).collect()).collect())
}

fn cell(row: &[String], i: usize, file: &Path) -> Result<f64, String> {
    row.get(i).and_then(|c| c.parse::<f64>().ok()).ok_or(format!("{}: a bad number in column {i} of `{}`", file.display(), row.join(",")))
}

/// Everything a run left in `dir`, read back.
pub fn read_facts(dir: &Path) -> Result<(Facts, String), String> {
    let progress = dir.join("long-run-progress.json");
    let text = std::fs::read_to_string(&progress).map_err(|e| format!("{}: {e} (the run left no progress file)", progress.display()))?;
    let v: serde_json::Value = serde_json::from_str(&text).map_err(|e| format!("{}: {e}", progress.display()))?;
    let mut f = Facts {
        idle: v["idle"].as_bool().ok_or("long-run-progress.json has no idle")?,
        target_minutes: number(&v, "target_minutes")? as u64,
        played_seconds: number(&v, "seconds")?,
        finished: v["ended"].as_str() == Some("done"),
        ended: v["ended"].as_str().filter(|e| *e != "done").map(str::to_string),
        maps: v["maps"].as_array().ok_or("long-run-progress.json has no maps list")?.iter().map(|m| m.as_str().map(str::to_string).ok_or("a map in long-run-progress.json is not text")).collect::<Result<_, _>>()?,
        saves: number(&v, "saves")? as u32,
        loads: number(&v, "loads")? as u32,
        battles: number(&v, "battles")? as u32,
        menus: number(&v, "menus")? as u32,
        last: format!("{} cell {} walking to {}", v["map"].as_str().ok_or("long-run-progress.json has no map")?, v["cell"], match &v["goal"] {
            serde_json::Value::Null => "no leg yet",
            g => g.as_str().ok_or("long-run-progress.json: the goal is not text")?,
        }),
        skipped: v["skipped"].as_array().ok_or("long-run-progress.json has no skipped list")?.iter().map(|k| k.as_str().map(str::to_string).ok_or("a skipped leg is not text")).collect::<Result<_, _>>()?,
        ..Default::default()
    };
    let memory = dir.join("long-run-memory.csv");
    for r in csv_rows(&memory, MEMORY_HEADER)? {
        f.samples.push(Sample { minute: cell(&r, 0, &memory)? as u64, working_mb: cell(&r, 2, &memory)?, private_mb: cell(&r, 3, &memory)? });
    }
    let slow = dir.join("long-run-slow-frames.csv");
    for r in csv_rows(&slow, SLOW_HEADER)? {
        let changing = match r.get(4).map(String::as_str) {
            Some("1") => true,
            Some("0") => false,
            _ => return Err(format!("{}: the changing column of `{}` is not 0 or 1", slow.display(), r.join(","))),
        };
        let map = r.get(2).cloned().ok_or(format!("{}: no map in `{}`", slow.display(), r.join(",")))?;
        f.slow.push(Slow { seconds: cell(&r, 0, &slow)?, ms: cell(&r, 1, &slow)?, map, map_seconds: cell(&r, 3, &slow)?, changing });
    }
    // The run points the game's crash log at this folder (main.rs), so a panic's entry is here.
    let crash = dir.join("crash-log.txt");
    if crash.exists() {
        let t = std::fs::read_to_string(&crash).map_err(|e| format!("{}: {e}", crash.display()))?;
        if let Some(first) = t.lines().find(|l| !l.trim().is_empty()) {
            f.crash = Some(format!("{} ({})", first.trim(), crash.display()));
        }
    }
    // The game's own log (the runner keeps its standard error as a `.log` file in the folder): the softlock watch's lines (softlock.rs).
    let mut logs: Vec<PathBuf> = std::fs::read_dir(dir)
        .map_err(|e| format!("{}: {e}", dir.display()))?
        .filter_map(Result::ok)
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|x| x == "log"))
        .collect();
    logs.sort();
    for l in logs {
        let t = std::fs::read_to_string(&l).map_err(|e| format!("{}: {e}", l.display()))?;
        f.softlocks.extend(t.lines().filter(|x| x.contains("[softlock]")).map(str::to_string));
    }
    let command = v["command"].as_str().ok_or("long-run-progress.json has no command")?.to_string();
    Ok((f, command))
}

/// Judges the run in `dir`, writes `reports/long-run-1.0.0.txt` and `long-run-result.json` there, and returns the exit code (0 pass, 1 fail).
pub fn report_dir(dir: &Path) -> i32 {
    let (facts, command) = match read_facts(dir) {
        Ok(x) => x,
        Err(e) => {
            eprintln!("long-run: {e}");
            return 2;
        }
    };
    let v = verdict(&facts);
    let text = report(&facts, &v, &command);
    let out = (|| -> Result<(), String> {
        let reports = dir.join("reports");
        std::fs::create_dir_all(&reports).map_err(|e| format!("{}: {e}", reports.display()))?;
        write_whole(&reports.join("long-run-1.0.0.txt"), &text)?;
        let json = serde_json::json!({ "passed": v.passed, "failures": v.failures, "idle": facts.idle, "minutes_played": facts.played_seconds / 60.,
            "target_minutes": facts.target_minutes, "finished": facts.finished, "maps": facts.maps.len(), "battles": facts.battles, "menus": facts.menus,
            "saves": facts.saves, "loads": facts.loads, "samples": facts.samples.len(), "slow_frames": facts.slow.len(), "command": command });
        super::smoke_report::write(dir.join("long-run-result.json"), serde_json::to_string_pretty(&json).map_err(|e| e.to_string())?)
            .map_err(|e| format!("long-run-result.json: {e}"))
    })();
    print!("{text}");
    if let Err(e) = out {
        eprintln!("long-run: {e}");
        return 2;
    }
    i32::from(!v.passed)
}

// ---------------------------------------------------------------- the run

#[derive(Resource, Default)]
pub(super) struct LongRun {
    dir: Option<PathBuf>,
    idle: bool,
    target_s: f64,
    command: String,
    seed: u32,
    plan: Vec<String>,
    leg: usize,
    begun: bool,
    was_loading: bool,
    seconds: f64,
    frames: u64,
    next_sample: f64,
    next_progress: f64,
    next_save: f64,
    next_menu: f64,
    maps: BTreeSet<String>,
    skipped: Vec<String>,
    last_map: String,
    map_seconds: f64,
    was_in_battle: bool,
    menu_was_open: bool,
    battles: u32,
    menus: u32,
    saves: u32,
    loads: u32,
    done: bool,
    bad_args: Option<String>,
    learn_escaped: bool,
}

impl LongRun {
    pub fn from_args(args: &[String]) -> Self {
        let after = |flag: &str| args.iter().position(|a| a == flag).and_then(|i| args.get(i + 1));
        let Some(dir) = after("--long-run").map(PathBuf::from) else { return Self::default() };
        let idle = args.iter().any(|a| a == "--long-idle");
        // A flag with a value that is not what it asks for is an error that ends the run at its start, never a quiet default: the minutes are a
        // number above 0, the seed a whole number from 0 to 4294967295.
        let mut bad = None;
        let mut value = |flag: &str, ok: &dyn Fn(&str) -> bool, what: &str| -> Option<String> {
            let v = after(flag)?;
            if ok(v) {
                Some(v.clone())
            } else {
                bad = Some(format!("{flag} wants {what}, not `{v}`"));
                None
            }
        };
        let minutes = value("--long-minutes", &|v| v.parse::<f64>().is_ok_and(|n| n.is_finite() && n > 0.), "a number of minutes above 0")
            .and_then(|v| v.parse::<f64>().ok())
            .unwrap_or(if idle { 60. } else { 120. });
        let seed = value("--long-seed", &|v| v.parse::<u32>().is_ok(), "a whole number from 0 to 4294967295").and_then(|v| v.parse::<u32>().ok()).unwrap_or(DEFAULT_SEED);
        Self { dir: Some(dir), idle, target_s: minutes * 60., command: args.join(" "), seed, bad_args: bad, ..default() }
    }
    pub fn active(&self) -> bool {
        self.dir.is_some()
    }
    fn progress(&self, s: &Simulation, ended: Option<&str>) -> String {
        format!("{:#}", serde_json::json!({
            "command": self.command, "seed": self.seed, "idle": self.idle, "target_minutes": self.target_s / 60., "seconds": self.seconds, "frame": self.frames,
            "map": s.game.map, "cell": [s.game.position.0, s.game.position.1], "leg": self.leg, "plan": self.plan.len(), "maps": self.maps,
            "skipped": self.skipped, "battles": self.battles, "menus": self.menus, "saves": self.saves, "loads": self.loads, "ended": ended, "goal": self.plan.get(self.leg % self.plan.len().max(1)),
        }))
    }
    /// Ends the run at a fault of its own (the files could not be written, the save failed): the reason is on the standard error and in the
    /// progress file's `ended`, and the run's exit code is 1.
    fn fail(&mut self, why: String, s: &Simulation, exit: &mut MessageWriter<AppExit>) {
        eprintln!("long-run: {why}");
        if let Some(dir) = &self.dir {
            if let Err(e) = write_whole(&dir.join("long-run-progress.json"), &self.progress(s, Some(&format!("fault: {why}")))) {
                eprintln!("long-run: {e}");
            }
        }
        self.done = true;
        exit.write(AppExit::from_code(1));
    }
}

const PRESSED: [KeyCode; 12] = [
    KeyCode::ArrowUp, KeyCode::ArrowDown, KeyCode::ArrowLeft, KeyCode::ArrowRight, KeyCode::Space, KeyCode::Enter, KeyCode::Escape,
    KeyCode::Digit1, KeyCode::Digit2, KeyCode::Digit3, KeyCode::Digit4, KeyCode::Digit5,
];

#[allow(clippy::too_many_arguments)]
pub(super) fn drive(
    mut lr: ResMut<LongRun>,
    mut keys: ResMut<ButtonInput<KeyCode>>,
    mut s: ResMut<Simulation>,
    mut session: ResMut<persistence::Session>,
    mut p: ResMut<Preferences>,
    time: Res<Time<Real>>,
    mut field: ResMut<field_screen::Field>,
    mut battle: ResMut<battle_screen::Screen>,
    director: Res<super::battle_director::Director>,
    menu: Res<start_menu::StartMenu>,
    fade: Res<super::fade::Fade>,
    loading: super::smoke_clock::Loading,
    mut exit: MessageWriter<AppExit>,
) {
    let lr = &mut *lr;
    let Some(dir) = lr.dir.clone() else { return };
    for k in PRESSED {
        keys.release(k);
    }
    if lr.done {
        return;
    }
    let s = &mut *s;
    let dt = f64::from(time.delta_secs());
    if !lr.begun {
        if let Some(e) = lr.bad_args.take() {
            return lr.fail(e, s, &mut exit);
        }
        // The run's own saves folder and a Story game of its seed with a strong lead, as NEW GAME and the state-maker make one; the player
        // is put in Pallet Town. Nothing of the player's own saves is read or written.
        let world = s.world.clone();
        let saves = dir.join("saves");
        let made = std::fs::create_dir_all(&saves)
            .map_err(|e| format!("{}: {e}", saves.display()))
            .and_then(|()| write_whole(&dir.join("long-run-memory.csv"), &format!("{MEMORY_HEADER}\n")))
            .and_then(|()| write_whole(&dir.join("long-run-slow-frames.csv"), &format!("{SLOW_HEADER}\n")));
        if let Err(e) = made {
            return lr.fail(e, s, &mut exit);
        }
        *session = persistence::Session::open_with_seed(files::path(&saves, files::Slot::Manual(1)), true, &mut s.game, &world, lr.seed);
        let given = {
            let persistence::Session { data, state, .. } = &mut *session;
            data.id(LEAD.0).and_then(|species| {
                let mon = firered_native_prototype::core::Pokemon::create(data, &mut state.rng, species, LEAD.1, 32, None, firered_native_prototype::core::OtId::Player, state.trainer_id)?;
                state.party.clear();
                state.give_mon(data, mon)
            })
        };
        if let Err(e) = given {
            return lr.fail(format!("the lead {} could not be made: {e}", LEAD.0), s, &mut exit);
        }
        if lr.idle {
            lr.plan = vec![START_MAP.to_string()];
        } else {
            match plan_loop(&world, START_MAP, MIN_MAPS) {
                Ok(plan) => lr.plan = plan,
                Err(e) => return lr.fail(e, s, &mut exit),
            }
        }
        // Grid movement and the START menu, as a player's keys play them; battles come from the grass.
        p.free_move = false;
        let spawn = world.map(START_MAP).spawn;
        s.place(START_MAP, spawn, Some(Cell(0, -1)));
        lr.last_map = START_MAP.to_string();
        lr.maps.insert(START_MAP.to_string());
        lr.next_sample = SAMPLE_EVERY_S;
        lr.next_save = SAVE_EVERY_S;
        lr.next_menu = MENU_EVERY_S;
        lr.begun = true;
        return;
    }
    // A frame in which the view's files and people are still loading is not played (smoke_clock.rs, as the story smoke counts them), and the
    // frame after it is a frame of a change.
    if loading.pending() > 0 {
        lr.was_loading = true;
        return;
    }
    lr.seconds += dt;
    lr.frames += 1;
    let mut changing = lr.was_loading || field.in_transition() || fade.alpha() > 0.;
    lr.was_loading = false;
    if s.game.map != lr.last_map {
        lr.last_map = s.game.map.clone();
        lr.maps.insert(s.game.map.clone());
        lr.map_seconds = 0.;
        changing = true;
    } else {
        lr.map_seconds += dt;
    }
    if dt * 1000. > SLOW_MS {
        let row = format!("{:.3},{:.1},{},{:.3},{}", lr.seconds, dt * 1000., s.game.map, lr.map_seconds, u8::from(changing));
        if let Err(e) = append(&dir.join("long-run-slow-frames.csv"), &row) {
            return lr.fail(e, s, &mut exit);
        }
    }
    if lr.seconds >= lr.next_sample {
        let (working, private) = model_probe::memory_mb();
        let minute = (lr.next_sample / SAMPLE_EVERY_S) as u64;
        lr.next_sample += SAMPLE_EVERY_S;
        let row = format!("{minute},{:.1},{working:.1},{private:.1},{}", lr.seconds, s.game.map);
        if let Err(e) = append(&dir.join("long-run-memory.csv"), &row) {
            return lr.fail(e, s, &mut exit);
        }
    }
    if lr.seconds >= lr.next_progress {
        lr.next_progress = lr.seconds + PROGRESS_EVERY_S;
        if let Err(e) = write_whole(&dir.join("long-run-progress.json"), &lr.progress(s, None)) {
            return lr.fail(e, s, &mut exit);
        }
    }
    if lr.seconds >= lr.target_s {
        // The last minute's row is already written (the sample above); the progress file says done, and the verdict is made from the files.
        if let Err(e) = write_whole(&dir.join("long-run-progress.json"), &lr.progress(s, Some("done"))) {
            return lr.fail(e, s, &mut exit);
        }
        lr.done = true;
        exit.write(if report_dir(&dir) == 0 { AppExit::Success } else { AppExit::from_code(1) });
        return;
    }
    if lr.idle {
        return;
    }
    // A battle: fought as a player fights it, a key only when the game waits for one (a command, a line's button, the team chooser, the
    // move-learning question, the "change POK\u00e9MON?" question), the same states the softlock watch calls waiting for the player.
    if battle.active {
        if !lr.was_in_battle {
            lr.battles += 1;
        }
        lr.was_in_battle = true;
        let key = if !battle.learn.is_empty() {
            // "Forget which move?": B is "do not learn", then A answers the "Stop learning?" question, each when the game waits for a key.
            if director.choosing() || director.waiting_for_button() {
                lr.learn_escaped = !lr.learn_escaped;
                Some(if lr.learn_escaped { KeyCode::Escape } else { KeyCode::Space })
            } else {
                None
            }
        } else if battle.use_next.as_ref().is_some_and(|u| u.shift && u.answer.is_none()) {
            if director.waiting_for_button() {
                Some(KeyCode::Space)
            } else if director.choosing() {
                Some(KeyCode::Digit2)
            } else {
                None
            }
        } else if battle.team.is_some() {
            Some([KeyCode::Digit1, KeyCode::Digit2, KeyCode::Digit3, KeyCode::Digit4, KeyCode::Digit5, KeyCode::Digit6][(lr.frames % 6) as usize])
        } else if director.choosing() {
            Some(story_smoke::best_move(&battle))
        } else if director.waiting_for_button() || battle.after.is_some() {
            Some(KeyCode::Space)
        } else {
            None
        };
        if let Some(k) = key {
            keys.press(k);
        }
        return;
    }
    lr.was_in_battle = false;
    // A script's or a sign's text: passed with A, one press a frame (the game takes a key when it waits for one).
    if field.active() || s.game.dialogue.is_some() {
        keys.press(KeyCode::Space);
        return;
    }
    // The START menu, opened by the loop and closed again with the same key.
    if menu.open {
        if !lr.menu_was_open {
            lr.menus += 1;
        }
        lr.menu_was_open = true;
        keys.press(KeyCode::Enter);
        return;
    }
    lr.menu_was_open = false;
    if s.game.busy() {
        return;
    }
    if lr.seconds >= lr.next_save {
        lr.next_save += SAVE_EVERY_S;
        let path = files::path(&dir.join("saves"), files::Slot::Manual(1));
        if let Err(e) = session.save_now(&s.game) {
            return lr.fail(format!("the save at {:.1} minutes failed: {e}", lr.seconds / 60.), s, &mut exit);
        }
        lr.saves += 1;
        let saved = (s.game.map.clone(), s.game.position);
        let world = s.world.clone();
        *session = persistence::Session::open(path, true, &mut s.game, &world);
        if !session.error.is_empty() {
            return lr.fail(format!("the load at {:.1} minutes: {}", lr.seconds / 60., session.error), s, &mut exit);
        }
        // The rest of the launcher's Load (main.rs): the field and the battle start over, the player is placed. The run keeps the values it
        // started with (a test run is scripts-off, or as its switches say).
        field.reset_world(s);
        *field = field_screen::Field::new(session.state.rng.next16());
        battle.active = false;
        s.free = firered_native_prototype::free::Controller::new(&s.game);
        s.free_vector = [0., 0.];
        let (map, cell, facing) = (s.game.map.clone(), s.game.position, s.game.facing);
        s.place(&map, cell, Some(facing));
        s.dirty = true;
        if (map.clone(), cell) != saved {
            return lr.fail(format!("the load at {:.1} minutes put the player on {map} {cell:?}, the save was made on {} {:?}", lr.seconds / 60., saved.0, saved.1), s, &mut exit);
        }
        lr.loads += 1;
        return;
    }
    if lr.seconds >= lr.next_menu {
        lr.next_menu += MENU_EVERY_S;
        keys.press(KeyCode::Enter);
        return;
    }
    // The walk: one leg of the loop at a time, from where the player stands. A leg with no way is named and skipped (a leg that never arrives ends the loop short, and the verdict says how many maps were walked); the
    // loop's verdict counts the maps really walked.
    let Some(goal) = lr.plan.get(lr.leg % lr.plan.len()).cloned() else { return };
    let at = At { map: s.game.map.clone(), cell: s.game.position, elevation: s.game.elevation };
    let way = route(&s.world, &at, &goal, None);
    let arrived = way.as_ref().is_some_and(|v| v.is_empty());
    if arrived || way.is_none() {
        if !arrived {
            lr.skipped.push(format!("{goal}: no way (from {} {:?})", at.map, at.cell));
        }
        lr.leg += 1;
        return;
    }
    if let Some(d) = way.and_then(|v| v.first().copied()) {
        keys.press(story_smoke::arrow(d, &p));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn world() -> World {
        World::load(&firered_native_prototype::game_data("world.json")).unwrap()
    }

    fn facts() -> Facts {
        // A run that passes every rule: 120 minutes, memory steady, 44 maps, 12 saves and loads, one slow frame in the first minute.
        Facts {
            idle: false,
            target_minutes: 120,
            played_seconds: 7200.,
            finished: true,
            ended: None,
            samples: (1..=120).map(|m| Sample { minute: m, working_mb: 1500. + (m % 3) as f64, private_mb: 1400. }).collect(),
            slow: vec![Slow { seconds: 20., ms: 900., map: "pallet".into(), map_seconds: 5., changing: false }],
            maps: (0..44).map(|i| format!("map{i}")).collect(),
            saves: 12,
            loads: 12,
            battles: 30,
            menus: 24,
            crash: None,
            softlocks: Vec::new(),
            last: String::new(),
            skipped: Vec::new(),
        }
    }

    fn wrong(f: &Facts, word: &str) {
        let v = verdict(f);
        assert!(!v.passed, "this run passed, and it must fail on `{word}`");
        assert!(v.failures.iter().any(|l| l.contains(word)), "no failure names `{word}`: {:?}", v.failures);
        assert_eq!(v.failures.len(), 1, "one rule broken, one failure: {:?}", v.failures);
    }

    #[test]
    fn a_run_that_keeps_every_rule_passes() {
        let v = verdict(&facts());
        assert!(v.passed, "{:?}", v.failures);
    }

    #[test]
    fn each_rule_fails_on_its_own_and_is_named() {
        let mut f = facts();
        f.crash = Some("panic".into());
        wrong(&f, "crash: panic");
        let mut f = facts();
        f.softlocks = vec!["[softlock] no progress".into()];
        wrong(&f, "softlock: [softlock] no progress");
        let mut f = facts();
        f.finished = false;
        wrong(&f, "without finishing");
        let mut f = facts();
        f.finished = false;
        f.ended = Some("fault: the save at 10.0 minutes failed: disk full".into());
        wrong(&f, "on its own fault: the save at 10.0 minutes failed: disk full");
        let mut f = facts();
        f.samples.last_mut().unwrap().working_mb = 1500. * 1.11;
        wrong(&f, "percent from the");
        let mut f = facts();
        f.samples.iter_mut().find(|s| s.minute == 10).unwrap().working_mb = 1700.;
        f.samples.last_mut().unwrap().working_mb = 1500.;
        wrong(&f, "percent from the");
        let mut f = facts();
        f.samples.remove(30);
        wrong(&f, "not recorded every minute");
        let mut f = facts();
        f.slow.push(Slow { seconds: 900., ms: 251., map: "route1".into(), map_seconds: 61., changing: false });
        wrong(&f, "frame of 251 ms");
        let mut f = facts();
        for i in 3..8 {
            f.maps.remove(&format!("map{i}"));
        }
        wrong(&f, "walked 39 maps");
        let mut f = facts();
        f.saves = 11;
        wrong(&f, "11 saves in 12");
        let mut f = facts();
        f.loads = 0;
        wrong(&f, "0 loads in 12");
    }

    #[test]
    fn the_first_minute_on_a_map_and_the_frames_of_a_map_change_are_not_judged_and_memory_within_ten_percent_passes() {
        let mut f = facts();
        f.slow.push(Slow { seconds: 900., ms: 4000., map: "route1".into(), map_seconds: 59.9, changing: false });
        f.slow.push(Slow { seconds: 900., ms: 4000., map: "route2".into(), map_seconds: 300., changing: true });
        f.samples.last_mut().unwrap().working_mb = 1501. * 1.099;
        assert!(verdict(&f).passed, "{:?}", verdict(&f).failures);
    }

    #[test]
    fn a_run_cut_short_is_judged_on_what_it_played() {
        let mut f = facts();
        f.finished = false;
        f.played_seconds = 480.;
        f.samples.truncate(8);
        f.saves = 0;
        f.loads = 0;
        let v = verdict(&f);
        assert!(v.failures.iter().any(|l| l.contains("ended at 8.0 of 120 minutes")), "{:?}", v.failures);
        assert!(v.failures.iter().any(|l| l.contains("no memory row at minute 10")), "{:?}", v.failures);
        // Cut at exactly minute 10: the baseline is there, nothing after it to compare.
        f.played_seconds = 600.;
        f.samples = (1..=10).map(|m| Sample { minute: m, working_mb: 1500., private_mb: 1400. }).collect();
        assert!(verdict(&f).failures.iter().any(|l| l.contains("no memory row after minute 10")), "{:?}", verdict(&f).failures);
        assert!(!v.failures.iter().any(|l| l.contains("saves in")), "no full 10 minutes were played: {:?}", v.failures);
    }

    #[test]
    fn the_idle_run_asks_for_no_maps_saves_or_loads() {
        let mut f = facts();
        f.idle = true;
        f.target_minutes = 60;
        f.played_seconds = 3600.;
        f.samples.truncate(60);
        f.maps = ["pallet".to_string()].into();
        f.saves = 0;
        f.loads = 0;
        assert!(verdict(&f).passed, "{:?}", verdict(&f).failures);
    }

    fn folder(name: &str) -> firered_native_prototype::TestPath {
        let d = firered_native_prototype::TestPath::new(format!("long-run-test-{name}-{}", firered_native_prototype::test_run_id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    fn progress(ended: Option<&str>, seconds: f64) -> String {
        serde_json::json!({ "command": "game.exe --long-run X --long-seed 7", "seed": 7, "idle": false, "target_minutes": 120, "seconds": seconds,
            "map": "route1", "cell": [3, 4], "goal": "viridian", "skipped": ["x: no way (from a [1, 1])"], "maps": (0..44).map(|i| format!("map{i}")).collect::<Vec<_>>(), "battles": 3, "menus": 4, "saves": 12, "loads": 12, "ended": ended })
        .to_string()
    }

    fn memory_csv(minutes: u64, last_mb: f64) -> String {
        let mut t = format!("{MEMORY_HEADER}\n");
        for m in 1..=minutes {
            t.push_str(&format!("{m},{}.0,{},1400.0,pallet\n", m * 60, if m == minutes { last_mb } else { 1500. }));
        }
        t
    }

    #[test]
    fn a_finished_run_in_a_folder_is_judged_and_reported_in_minutes_and_mb() {
        let d = folder("pass");
        std::fs::write(d.join("long-run-progress.json"), progress(Some("done"), 7200.)).unwrap();
        std::fs::write(d.join("long-run-memory.csv"), memory_csv(120, 1550.)).unwrap();
        // One slow frame in the game's own map change: counted, not judged.
        std::fs::write(d.join("long-run-slow-frames.csv"), format!("{SLOW_HEADER}\n3000.000,900.0,route1,0.5,1\n")).unwrap();
        assert_eq!(report_dir(&d), 0);
        let text = std::fs::read_to_string(d.join("reports").join("long-run-1.0.0.txt")).unwrap();
        assert!(text.starts_with("long run loop: PASS\n"), "{text}");
        assert!(text.contains("played 120.0 of 120 minutes (finished)"), "{text}");
        assert!(text.contains("last seen: route1 cell [3,4] walking to viridian"), "{text}");
        assert!(text.contains("skipped leg x: no way (from a [1, 1])"), "{text}");
        assert!(text.contains("memory: 1500 MB at minute 10, 1550 MB at minute 120"), "{text}");
        assert!(text.contains("to see it again: game.exe --long-run X --long-seed 7"), "{text}");
        let result: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(d.join("long-run-result.json")).unwrap()).unwrap();
        assert_eq!(result["passed"], true);
        assert_eq!(result["slow_frames"], 1);
        assert!(text.contains("frames over 250 ms: 1 in all, 0 judged"), "{text}");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn a_game_that_died_is_known_from_its_files_with_its_crash_and_its_softlock_line() {
        let d = folder("dead");
        // Killed at 25 minutes: the progress file never said "done".
        std::fs::write(d.join("long-run-progress.json"), progress(None, 1530.)).unwrap();
        std::fs::write(d.join("long-run-memory.csv"), memory_csv(25, 1500.)).unwrap();
        std::fs::write(d.join("crash-log.txt"), "panic at src/x.rs: boom\nbacktrace\n").unwrap();
        std::fs::write(d.join("game.log"), "start\n[softlock] no progress for 60 game seconds: map route1\n").unwrap();
        assert_eq!(report_dir(&d), 1);
        let text = std::fs::read_to_string(d.join("reports").join("long-run-1.0.0.txt")).unwrap();
        assert!(text.contains("long run loop: FAIL"), "{text}");
        assert!(text.contains("played 25.5 of 120 minutes (NOT finished)"), "{text}");
        assert!(text.contains("last seen: route1"), "{text}");
        assert!(text.contains("FAIL crash: panic at src/x.rs: boom"), "{text}");
        assert!(text.contains("FAIL softlock: [softlock] no progress for 60 game seconds: map route1"), "{text}");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn a_folder_without_a_progress_file_or_with_a_changed_column_is_an_error_not_a_pass() {
        let d = folder("bad");
        assert_eq!(report_dir(&d), 2);
        std::fs::write(d.join("long-run-progress.json"), progress(Some("done"), 7200.)).unwrap();
        std::fs::write(d.join("long-run-memory.csv"), "minute,mb\n1,2\n").unwrap();
        assert_eq!(report_dir(&d), 2);
        std::fs::write(d.join("long-run-memory.csv"), memory_csv(120, 1500.)).unwrap();
        std::fs::write(d.join("long-run-slow-frames.csv"), format!("{SLOW_HEADER}\n3000.0,900.0,route1,0.5,maybe\n")).unwrap();
        assert_eq!(report_dir(&d), 2);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn a_whole_write_leaves_no_half_file_and_an_append_adds_a_line() {
        let d = folder("write");
        let p = d.join("a.json");
        write_whole(&p, "one").unwrap();
        write_whole(&p, "two").unwrap();
        assert_eq!(std::fs::read_to_string(&p).unwrap(), "two");
        assert!(!p.with_extension("tmp").exists());
        let c = d.join("a.csv");
        append(&c, "x").unwrap();
        append(&c, "y").unwrap();
        assert_eq!(std::fs::read_to_string(&c).unwrap(), "x\ny\n");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn the_loop_goes_through_at_least_forty_maps_all_reachable_from_pallet_town_and_back() {
        let w = world();
        let plan = plan_loop(&w, START_MAP, MIN_MAPS).unwrap();
        let first: BTreeSet<&String> = plan.iter().collect();
        assert!(first.len() >= MIN_MAPS, "{} distinct maps", first.len());
        assert_eq!(plan.first().map(String::as_str), Some(START_MAP));
        assert_eq!(plan.last().map(String::as_str), Some(START_MAP));
        let m = w.map(START_MAP);
        let from = At { map: START_MAP.into(), cell: m.spawn, elevation: m.elevation(m.spawn) };
        for id in &plan {
            assert!(id == START_MAP || route(&w, &from, id, None).is_some(), "{id} is not reachable from {START_MAP}");
        }
        // The same world gives the same loop (a rerun walks the same maps).
        assert_eq!(plan, plan_loop(&w, START_MAP, MIN_MAPS).unwrap());
    }

    #[test]
    fn a_world_that_gives_too_few_maps_is_an_error_naming_how_many() {
        let w = world();
        let e = plan_loop(&w, START_MAP, 100_000).unwrap_err();
        assert!(e.contains("the loop needs 100000"), "{e}");
        assert!(plan_loop(&w, "no_such_map", 40).unwrap_err().contains("no map no_such_map"));
    }

    #[test]
    fn the_arguments_read_the_minutes_the_seed_and_the_idle_mode() {
        let a = |v: &[&str]| LongRun::from_args(&v.iter().map(|s| s.to_string()).collect::<Vec<_>>());
        assert!(!a(&["x"]).active());
        let l = a(&["x", "--long-run", "D"]);
        assert!((l.target_s - 7200.).abs() < f64::EPSILON && !l.idle && l.seed == DEFAULT_SEED);
        let i = a(&["x", "--long-run", "D", "--long-idle", "--long-seed", "9"]);
        assert!((i.target_s - 3600.).abs() < f64::EPSILON && i.idle && i.seed == 9);
        assert_eq!(a(&["x", "--long-run", "D", "--long-minutes", "soon"]).bad_args.as_deref(), Some("--long-minutes wants a number of minutes above 0, not `soon`"));
        assert_eq!(a(&["x", "--long-run", "D", "--long-seed", "-"]).bad_args.as_deref(), Some("--long-seed wants a whole number from 0 to 4294967295, not `-`"));
        for v in ["0", "-5", "NaN", "inf"] {
            assert!(a(&["x", "--long-run", "D", "--long-minutes", v]).bad_args.is_some(), "minutes {v}");
        }
        for v in ["1.5", "-3", "NaN", "4294967296"] {
            assert!(a(&["x", "--long-run", "D", "--long-seed", v]).bad_args.is_some(), "seed {v}");
        }
        let m = a(&["x", "--long-run", "D", "--long-minutes", "12"]);
        assert!((m.target_s - 720.).abs() < f64::EPSILON);
    }
}

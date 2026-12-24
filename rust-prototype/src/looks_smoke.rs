//! `--battle-looks-smoke` (0.11.0 "a look for every move", ML-1, step L1), hidden and silent: plays EVERY move the game ships
//! in a hidden battle and fails if a move has no row, a look runs longer than six seconds, a look draws nothing, a look leaves
//! a part on the stage, a Pokemon is not exactly on its spot after it, or anything panics. It prints how many moves each recipe
//! got. First one real turn goes through the engine (a key press, the engine's own events, the director, the stage) and must
//! show a look; then each move's event (the engine's `AttackAnimation`, with the move's id, its side and class) goes through
//! the director's own `turn_beats` to the stage, alternating the side that uses it. The game's time runs fast (nothing in a look
//! reads the clock but the director's).
//!
//! `--battle-looks-pictures MOVE_A,MOVE_B` instead takes six stills of each move's look (400 px a tile once strung) at set
//! moments of it, with the game's time slowed: `--battle-looks-foe ONIX` (the foe's kind, default CATERPIE) and
//! `--battle-looks-user 0|1` (which side uses the move), `--battle-looks-level N` (the lead's and the foe's level), `--battle-looks-scenes full|plain|off` (BATTLE SCENES). Pictures: looks-<move>-<n>.png next to the exe.
use super::{Simulation, battle_director, battle_screen, battle_stage, field_screen, models, move_look, move_screen, persistence};
use bevy::prelude::*;
use bevy::render::view::screenshot::ScreenshotCaptured;
use firered_native_prototype::move_looks;
use firered_native_prototype::show::{AttackClass, ShowEvent};
use firered_native_prototype::Cell;
use std::collections::BTreeMap;
use std::path::PathBuf;

/// The moments of a look (parts of its length) the six stills are taken at: the start, the way out, the hit, just after it,
/// the way back and the end.
const STILLS: [f32; 6] = [0.05, 0.2, 0.4, 0.0, -1.0, 0.97];
/// The stills of a Mega Evolution scene (MG-10), as parts of its length: the stones glow, the light gathers, the sphere closes, the
/// model changes inside it (the row's `hit`, half), the sphere breaks, the flash, the rings, the mark.
const SCENE_STILLS: [f32; 8] = [0.05, 0.2, 0.34, 0.48, 0.54, 0.62, 0.78, 0.97];
/// A look not over after this many frames of the game stands stuck.
const STUCK_FRAMES: u32 = 4000;
/// A frame longer than this while a look plays fails the run when the game built something in it and worked through it (nothing is built or
/// compiled for the first time during a look): `outside_the_kit`.
const SLOW_FRAME_MS: f32 = 50.;

/// What a frame cost the machine, read from Windows each frame (the check's own evidence for a slow frame, 0.18.2: a 50 ms frame that built nothing is
/// named by these numbers, not guessed): this process's CPU time (user + kernel, every thread) and the whole PC's busy share, both since the last frame. The play
/// test's watcher reads the same numbers for its slow frames (story_watch.rs).
#[derive(Clone, Copy, Default)]
pub(super) struct Cost {
    /// Hundreds of nanoseconds of this process's CPU, and of the PC's busy and total CPU (all cores), at the reading.
    process: u64,
    busy: u64,
    total: u64,
}
/// None when Windows could not give the numbers (the check then fails, named: a frame's cost is never made up).
#[cfg(windows)]
pub(super) fn read_cost() -> Option<Cost> {
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetCurrentProcess() -> isize;
        fn GetProcessTimes(process: isize, creation: *mut u64, exit: *mut u64, kernel: *mut u64, user: *mut u64) -> i32;
        fn GetSystemTimes(idle: *mut u64, kernel: *mut u64, user: *mut u64) -> i32;
    }
    let (mut c, mut e, mut pk, mut pu, mut idle, mut sk, mut su) = (0u64, 0u64, 0u64, 0u64, 0u64, 0u64, 0u64);
    // SAFETY: both calls fill caller-owned FILETIMEs (8 bytes each, read here as u64) and read nothing else.
    let ok = unsafe { GetProcessTimes(GetCurrentProcess(), &mut c, &mut e, &mut pk, &mut pu) != 0 && GetSystemTimes(&mut idle, &mut sk, &mut su) != 0 };
    // GetSystemTimes' kernel time includes the idle time.
    ok.then(|| Cost { process: pk + pu, busy: (sk + su).saturating_sub(idle), total: sk + su })
}
#[cfg(not(windows))]
pub(super) fn read_cost() -> Option<Cost> {
    None
}
/// This process's commit in MB (its private bytes: what it has asked Windows to back, on the card's side too), None where Windows gives no number.
/// Read behind each move: flat from the start is the game's own size, growing move by move is something kept (the 9.7 GB of 12-22's run).
#[cfg(windows)]
fn commit_mb() -> Option<u64> {
    #[repr(C)]
    #[derive(Default)]
    struct Counters {
        size: u32,
        page_faults: u32,
        rest: [usize; 8],
        private_usage: usize,
    }
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetCurrentProcess() -> isize;
        fn K32GetProcessMemoryInfo(process: isize, counters: *mut Counters, size: u32) -> i32;
    }
    let size = std::mem::size_of::<Counters>() as u32;
    let mut out = Counters { size, ..Default::default() };
    // SAFETY: the call fills a caller-owned PROCESS_MEMORY_COUNTERS_EX of the size it is told and reads nothing else.
    let ok = unsafe { K32GetProcessMemoryInfo(GetCurrentProcess(), &mut out, size) != 0 };
    ok.then(|| out.private_usage as u64 >> 20)
}
#[cfg(not(windows))]
fn commit_mb() -> Option<u64> {
    None
}
/// The frame's cost between two readings: (this process's CPU in ms, the share of the whole PC's CPU that was busy). Both move in Windows' clock
/// ticks (about 15.6 ms): a frame's CPU is a whole number of ticks, 0 when the process ran less than one, and the busy share of one short frame can
/// pass 100 (a tick counted in it that began before it). The share is None when Windows' system clock did not move between the readings.
pub(super) fn cost_between(before: Cost, now: Cost) -> (f32, Option<f32>) {
    let total = now.total - before.total;
    let busy = (total > 0).then(|| (now.busy - before.busy) as f32 / total as f32 * 100.);
    ((now.process - before.process) as f32 / 10_000., busy)
}

/// Why a frame over `SLOW_FRAME_MS` while a look played is not the kit's (None: it is, and it fails the run). The kit's when the game built
/// something in it (`made` shared materials, or the look's pieces on its first frame) and worked through it: this process's CPU time in the frame
/// (`cpu_ms`, every thread: the main world, the render world's pipelines and uploads, the task pool) over the same bar, the way the play test's
/// watcher judges a spike by the game's own work (story_watch.rs). A frame the process did not work through waited on the PC (other games, an
/// import, memory paged out) or on something outside the process; its line names the stall and the render frame beside it. C09 failed so at
/// 9d039ccf (MOVE_BULLET_SEED's first frame, 140 ms, the kit's own part 0.03 ms, beside 242 stalls of up to 8 s) and at 02041f38 (MOVE_WILL_O_WISP's
/// first frame, 73 ms, this process at 0 ms of CPU and the PC 2% busy). With no CPU numbers (not Windows) the wall time alone.
fn outside_the_kit(made: u32, pieces_made: bool, look_frame: u32, cpu_ms: Option<f32>) -> Option<String> {
    if made == 0 && (look_frame != 1 || !pieces_made) {
        return Some("nothing built in it".into());
    }
    let cpu = cpu_ms?;
    (cpu <= SLOW_FRAME_MS).then(|| format!("the process did not work through it: {cpu:.0} ms of CPU in it, not over {SLOW_FRAME_MS} ms"))
}

#[derive(Clone, Copy, Debug, PartialEq, Default)]
enum Phase {
    #[default]
    Starter,
    /// `--battle-looks-shiny`: the team screen with a shiny lead, a still of it.
    Team,
    Begin,
    Opening,
    Real,
    Moves,
}

/// How a move is played: its look; a move with no effect; a multi-hit move; a two-turn move's two turns; a look cut off.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Kind {
    Plain,
    NoEffect,
    Multi,
    TwoTurn,
    Cut,
}

impl Kind {
    fn word(self) -> &'static str {
        match self {
            Kind::Plain => "plain",
            Kind::NoEffect => "no effect",
            Kind::Multi => "multi-hit",
            Kind::TwoTurn => "two turns",
            Kind::Cut => "cut by the battle's end",
        }
    }
}

/// Whether a picture run writes the move's words into the box for a look played this way (the box else keeps the real turn's).
fn says_words(kind: Kind) -> bool {
    !matches!(kind, Kind::Cut)
}

#[derive(Resource, Default)]
pub(super) struct LooksSmoke {
    result: Option<PathBuf>,
    phase: Phase,
    /// The frames in which nothing was loading: `frames` counts these only (smoke_clock.rs, D-946).
    clock: super::smoke_clock::Frames,
    /// The first move waits for the first drawn frame with nothing left to load (the stills of the moves before it would show later ones).
    first_draw: super::smoke_clock::FirstDraw,
    /// The commit at the first move's start and behind each move: (the move just played, or "start"; MB).
    commit: Vec<(String, Option<u64>)>,
    commit_at: Option<usize>,
    frames: u32,
    phase_frames: u32,
    /// The moves to play: (id, class, on itself), and the one being played.
    moves: Vec<(String, AttackClass, bool)>,
    at: usize,
    injected: bool,
    move_frames: u32,
    sub: u8,
    cut_done: bool,
    serials: Vec<u32>,
    charge_flags: Vec<bool>,
    kinds_played: BTreeMap<String, u32>,
    parts_max: usize,
    max_t: f32,
    settle: u32,
    stills: usize,
    pictures: bool,
    /// `--battle-looks-sheet`: every move once, ONE still at its hit, at the game's own pace (the per-type contact sheets).
    sheet: bool,
    foe: String,
    /// The player's lead kind for a picture run (`--battle-looks-lead`): the pair of kinds is the lead and the foe.
    lead: Option<String>,
    /// `--battle-looks-level N`: the level of a picture run's lead and of the foe (else the lead 5 and the foe 3: the run is about the looks).
    level: Option<u8>,
    user: Option<usize>,
    /// The worst frame (milliseconds of the real clock) while each move's look played, and the worst of the run.
    worst_ms: BTreeMap<String, f32>,
    /// Every frame over 50 ms while a look played: the move, the frame's number in its look, how long it took.
    slow: Vec<String>,
    /// Frames over 50 ms that were not the kit's (`outside_the_kit`: nothing built, or the process did not work through it): reported, with
    /// why, and not failed.
    outside: Vec<String>,
    /// Each line of `slow` (true) or `outside` (false), by its index, with its frame's start and end: at the run's end the line is told what the
    /// machine and the render world did beside it (stutter_smoke::machine_beside; the render world's frame is stamped only once it has ended).
    beside: Vec<(bool, usize, std::time::Instant, std::time::Instant)>,
    look_frame: u32,
    /// The instant this check last ran (once a frame, the start of the game's own frame) and the reading of the cost then; the cost of every frame
    /// while a look played, by whether it was the look's first: (wall ms, process CPU ms, PC busy %).
    last_drive: Option<std::time::Instant>,
    last_cost: Option<Cost>,
    first_frames: Vec<(f32, f32, Option<f32>)>,
    other_frames: Vec<(f32, f32, Option<f32>)>,
    made_start: u32,
    made_seen: u32,
    made_now: u32,
    move_worst: f32,
    real_look: Option<String>,
    /// `--battle-looks-modern` with `--battle-looks-only MOVE_X`: the lead's one move is that added move, MODERN BATTLES on, BATTLE SCENES FULL (the owner's
    /// own rules): the REAL turn (the key, the engine, the director) must show that move's look (the SEED BOMB find, 2026-12-07).
    modern: Option<String>,
    failures: Vec<String>,
    /// How many moves each recipe got, and how many of them had a look drawn (all of them, or a failure is written).
    recipes: BTreeMap<String, u32>,
    drawn: u32,
    /// The sounds the move being played asked for, and the total over the moves (ML-6: a look that asks for none fails).
    cues_total: u32,
    /// How many cues asked for a sound whose file is not in the installed set (Setup did not render it): said as a number.
    missing: u32,
    /// Whether Setup's rendered sounds are installed here at all (a hidden run in a bare folder has none: then `missing` is 0).
    installed: bool,
    models_checked: u32,
    /// The tasks the looks played, by kind (the director's count), and each side's rest scale before the case.
    tasks_played: BTreeMap<String, u32>,
    tasks_inexact: u32,
    tasks_not_ours: u32,
    rest_scale: [f32; 4],
    /// `--battle-looks-when tint|shake|backdrop|wash|hit`: a picture run takes ONE still of each look, at the first frame its screen
    /// task shows (a whole-view flash, a shake, the dimmed backdrop, a colour wash on a Pokemon) or at its hit.
    when: String,
    /// `--battle-looks-late`: the one still of `--battle-looks-when hit` is taken a little after the hit (a library emitter made at
    /// the hit has drawn nothing yet at the hit itself).
    late: bool,
    /// `--battle-looks-times 0.1,0.4,0.7`: stills at these game seconds after the move's first look began (not at the look's own
    /// moments: a look that waits for its attacker's clip shows nothing at its own start), at the game's own pace.
    times: Vec<f32>,
    since: f32,
    times_done: usize,
    /// `--battle-looks-double`: the battle is a double battle (four battlers); the user is battler 0 (or `--battle-looks-user`).
    double: bool,
    /// Real milliseconds of every frame while a look played: the frame-time counts of a run (DENSE PARTICLES on or off).
    frame_ms: Vec<f32>,
    shots: Vec<String>,
    /// `--battle-looks-shiny` (SH-7): the proof of 0.18.0 part A: the team screen's shiny lead and a shiny wild foe's sparkle.
    shiny: bool,
    shiny_notes: Vec<String>,
    shiny_stills: u32,
    /// `--battle-looks-size` (SZ-8): the proof of 0.18.0 part B in a battle: a wild Pidgey made XL (scalar 250) comes out drawn larger; a still of it.
    size_proof: bool,
    /// `--battle-looks-kind` (D-1164): one wild battle with the foe `--battle-looks-foe` names; its model must be drawn (never FireRed's picture standing in) and, for a kind past 151, come from Brilliant Diamond's files; one still.
    kind_proof: bool,
    /// `--battle-looks-foe A,B,C`: the kinds played in turn in this one game (a kinds run); `foe` is the one in turn, `kind_at` its place.
    foes: Vec<String>,
    kind_at: usize,
    kind_results: Vec<KindResult>,
    stars_max: usize,
    sparkle_frames: u32,
    done: bool,
}

impl LooksSmoke {
    pub fn new(enabled: bool, result: PathBuf) -> Self {
        let args: Vec<String> = std::env::args().collect();
        let after = |flag: &str| args.iter().position(|a| a == flag).and_then(|i| args.get(i + 1)).cloned();
        let named = after("--battle-looks-pictures");
        let sheet = args.iter().any(|a| a == "--battle-looks-sheet");
        let table = firered_native_prototype::battle::modern_table();
        let class_of = |id: &str| match table["moves"].get(id).or_else(|| table["added_moves"].get(id)).and_then(|m| m["category"].as_str()) {
            Some("Physical") => AttackClass::Physical,
            Some("Special") => AttackClass::Special,
            _ => AttackClass::Status,
        };
        let looks = move_looks::looks();
        // `--battle-looks-only A,B`: just these moves, all their cases, no stills (the stall hunt).
        let only = after("--battle-looks-only");
        let ids: Vec<String> = match named.as_ref().filter(|_| !sheet).or(only.as_ref()) {
            Some(list) => list.split(',').map(str::trim).filter(|s| !s.is_empty()).map(str::to_string).collect(),
            None => {
                let mut v: Vec<String> = looks_ids();
                v.sort();
                v
            }
        };
        let moves = ids
            .into_iter()
            .map(|id| {
                // On itself: the row's end is the user's own (an aura, the user's own stat arrows).
                let at_self = looks.row(&id).and_then(|r| move_looks::anchor(&r.end)).is_some_and(|a| a.user) || move_looks::is_stat_look(&id);
                let class = class_of(&id);
                (id, class, at_self)
            })
            .collect();
        if enabled {
            super::stutter_smoke::start_stall_probe();
        }
        let foes = parse_foes(after("--battle-looks-foe").as_deref());
        Self {
            result: enabled.then_some(result),
            moves,
            pictures: named.is_some() || sheet,
            sheet,
            foe: foes[0].clone(),
            foes,
            modern: args.iter().any(|a| a == "--battle-looks-modern").then(|| only.clone().unwrap_or_default().split(',').next().unwrap_or_default().trim().to_string()).filter(|m| !m.is_empty()),
            lead: after("--battle-looks-lead").map(|s| s.to_uppercase()),
            level: after("--battle-looks-level").map(|s| match s.parse::<u8>() {
                Ok(l) if (1..=100).contains(&l) => l,
                _ => panic!("--battle-looks-level {s}: a level is a number from 1 to 100"),
            }),
            user: after("--battle-looks-user").and_then(|s| s.parse().ok()),
            when: after("--battle-looks-when").unwrap_or_default(),
            double: args.iter().any(|a| a == "--battle-looks-double"),
            shiny: args.iter().any(|a| a == "--battle-looks-shiny"),
            size_proof: args.iter().any(|a| a == "--battle-looks-size"),
            kind_proof: args.iter().any(|a| a == "--battle-looks-kind"),
            late: args.iter().any(|a| a == "--battle-looks-late"),
            times: after("--battle-looks-times").map(|l| l.split(',').filter_map(|s| s.trim().parse().ok()).collect()).unwrap_or_default(),
            since: 0.,
            times_done: 0,
            ..default()
        }
    }
}

/// The foes of a kinds run: `--battle-looks-foe A,b,C` names several kinds, played in turn in one game; one name is a list of one.
fn parse_foes(arg: Option<&str>) -> Vec<String> {
    let list: Vec<String> = arg.unwrap_or("CATERPIE").split(',').map(|n| n.trim().to_uppercase()).filter(|n| !n.is_empty()).collect();
    if list.is_empty() { vec!["CATERPIE".into()] } else { list }
}

/// What a kind's battle showed (D-1164): read in `Phase::Opening` and judged by `kind_verdict`.
struct KindFacts {
    key: String,
    dex: u16,
    file: String,
    held: bool,
    drawn: usize,
    picture: usize,
    from_bd: bool,
}

/// The faults of one kind, in today's wording (the key first); none = the kind passes.
fn kind_verdict(f: &KindFacts) -> Vec<String> {
    let key = &f.key;
    let mut reasons = Vec::new();
    if !f.held {
        reasons.push(format!("{key}: the catalog holds no model of it"));
    }
    if f.drawn == 0 {
        reasons.push(format!("{key}: no model of it is drawn in the battle"));
    }
    if f.picture > 0 {
        reasons.push(format!("{key}: FireRed's picture stands in for its model"));
    }
    if f.dex > 151 && !f.from_bd {
        reasons.push(format!("{key}: kind {} is not drawn from Brilliant Diamond's files ({})", f.dex, f.file));
    }
    reasons
}

/// One kind's result: its note (today's text), and the faults it had (its own, so one cannot end the run).
struct KindResult {
    key: String,
    dex: u16,
    note: String,
    reasons: Vec<String>,
}

enum Next {
    Another(String),
    Done,
}

/// What follows the kind at `at`: the next kind of the list, or the end. A kind's faults never end the run.
fn next_kind(foes: &[String], at: usize) -> Next {
    match foes.get(at + 1) {
        Some(name) => Next::Another(name.clone()),
        None => Next::Done,
    }
}

/// Ends the wild battle of the kind just judged and starts the next kind's turn (`Phase::Begin` waits for the battle to be gone first).
/// False when that was the last kind: the caller finishes the run.
fn kind_advance(sm: &mut LooksSmoke, battle: &mut battle_screen::Screen) -> bool {
    match next_kind(&sm.foes, sm.kind_at) {
        Next::Another(name) => {
            sm.kind_at += 1;
            sm.foe = name;
            sm.shiny_stills = 0;
            sm.phase = Phase::Begin;
            sm.phase_frames = 0;
            // The player wins: the game's own end-of-battle systems run (the tests end a battle this way).
            battle.battle.winner = Some(0);
            battle.active = false;
            true
        }
        Next::Done => false,
    }
}

/// The kinds of the list not yet played, from the one at `kind_at` on (the one in turn included).
fn kinds_left(sm: &LooksSmoke) -> String {
    sm.foes.iter().skip(sm.kind_at).cloned().collect::<Vec<_>>().join(",")
}

/// A fault that stops a kind before its facts are read (no foe, no battle, out of time), in a run of several kinds: it is that kind's result and the
/// next kind is played. True when another kind began; false = the last kind (or a run of one): the caller records the fault the old way and finishes.
fn kind_gives_up(sm: &mut LooksSmoke, battle: &mut battle_screen::Screen, reason: String) -> bool {
    if !sm.kind_proof || sm.foes.len() < 2 {
        return false;
    }
    let key = firered_native_prototype::battle::kind_key_of(&sm.foe);
    sm.kind_results.push(KindResult { key: key.clone(), dex: 0, note: String::new(), reasons: vec![format!("{key}: {reason}")] });
    kind_advance(sm, battle)
}

/// The report's `kind_proof` (the old key `notes`, one line a kind in the order played, and `results`) and the run's failures (every kind's faults).
fn kind_report(results: &[KindResult]) -> (serde_json::Value, Vec<String>) {
    let notes: Vec<&str> = results.iter().filter(|r| !r.note.is_empty()).map(|r| r.note.as_str()).collect();
    let rows: Vec<serde_json::Value> = results
        .iter()
        .map(|r| serde_json::json!({"key": r.key, "dex": r.dex, "pass": r.reasons.is_empty(), "note": r.note, "reasons": r.reasons}))
        .collect();
    let failures = results.iter().flat_map(|r| r.reasons.iter().cloned()).collect();
    (serde_json::json!({"notes": notes, "results": rows}), failures)
}

/// The first still the run asked for whose capture has not come back (`recorded` says whether a still's file is written), if any.
fn first_unwritten<'a>(shots: &'a [String], recorded: impl Fn(&str) -> bool) -> Option<&'a String> {
    shots.iter().find(|n| !recorded(n))
}

/// Whether the next timed still (`--battle-looks-times`) is due: the clock has reached the time of the next one not yet taken. The caller takes
/// at most one a frame (the engine saves one picture of a window per frame and skips the rest), so the stills come out in order, one file each.
fn still_due(since: f32, times: &[f32], done: usize) -> bool {
    done < times.len() && since >= times[done]
}

#[cfg(test)]
mod tests {
    /// A still holds the script and the frame after it has no time of its own (`drive` drops the one before it): a look that is
    /// still playing then goes on, and that frame is not timed.
    #[test]
    fn the_frame_after_a_held_still_is_not_timed_and_its_look_goes_on() {
        assert_eq!(super::look_frame_ms(true, None), None);
        assert_eq!((super::look_frame_ms(true, Some(16.)), super::look_frame_ms(false, Some(16.))), (Some(16.), None));
    }

    /// Seen: TRIPLE KICK played while the box still said TACKLE, the real turn's move.
    #[test]
    fn a_picture_runs_box_says_the_move_it_shows_however_it_is_played() {
        use super::Kind;
        let said = [Kind::Plain, Kind::NoEffect, Kind::Multi, Kind::TwoTurn, Kind::Cut].map(super::says_words);
        assert_eq!(said, [true, true, true, true, false]);
    }

    /// The commit figure is this process's own: it is read, and memory the process takes shows in it. The figure is the whole process's, so
    /// beside the other tests what they free can hide what is taken here: it is read in a run of this test alone (a process of its own).
    #[cfg(windows)]
    #[test]
    fn the_commit_figure_follows_the_process_s_own_memory() {
        const ALONE: &str = "FR3D_TEST_COMMIT_ALONE";
        if std::env::var_os(ALONE).is_none() {
            let name = concat!(module_path!(), "::the_commit_figure_follows_the_process_s_own_memory");
            let name = name.split_once("::").expect("the crate's name leads the path").1;
            let run = std::process::Command::new(std::env::current_exe().expect("the test binary")).args([name, "--exact", "--nocapture"]).env(ALONE, "1").output().expect("the run alone starts");
            let said = String::from_utf8_lossy(&run.stdout).into_owned() + &String::from_utf8_lossy(&run.stderr);
            assert!(run.status.success() && said.contains("1 passed"), "{said}");
            return;
        }
        let before = super::commit_mb().expect("Windows gives the figure");
        let held = vec![1u8; 512 << 20];
        let after = super::commit_mb().expect("Windows gives the figure");
        std::hint::black_box(&held);
        assert!(before > 0 && after >= before + 400, "{before} MB, then {after} MB with 512 MB more held");
    }

    use super::{first_unwritten, outside_the_kit, still_due};

    fn facts(key: &str, dex: u16, held: bool, drawn: usize, picture: usize, from_bd: bool) -> super::KindFacts {
        super::KindFacts { key: key.into(), dex, file: format!("models/bd{dex:04}/{key}.glb"), held, drawn, picture, from_bd }
    }

    #[test]
    fn a_foe_list_is_read_in_order_and_one_name_is_a_list_of_one() {
        assert_eq!(super::parse_foes(Some("chikorita,BAYLEEF, c")), vec!["CHIKORITA", "BAYLEEF", "C"]);
        assert_eq!(super::parse_foes(Some("onix")), vec!["ONIX"]);
        assert_eq!(super::parse_foes(None), vec!["CATERPIE"]);
        assert_eq!(super::parse_foes(Some("a,,b,")), vec!["A", "B"]);
    }

    #[test]
    fn the_verdict_names_each_fault_of_a_kind() {
        assert!(super::kind_verdict(&facts("CHIKORITA", 152, true, 1, 0, true)).is_empty());
        assert_eq!(super::kind_verdict(&facts("CHIKORITA", 152, false, 1, 0, true)), vec!["CHIKORITA: the catalog holds no model of it"]);
        assert_eq!(super::kind_verdict(&facts("CHIKORITA", 152, true, 0, 0, true)), vec!["CHIKORITA: no model of it is drawn in the battle"]);
        assert_eq!(super::kind_verdict(&facts("CHIKORITA", 152, true, 1, 1, true)), vec!["CHIKORITA: FireRed's picture stands in for its model"]);
        let r = super::kind_verdict(&facts("CHIKORITA", 152, true, 1, 0, false));
        assert_eq!(r.len(), 1);
        assert!(r[0].starts_with("CHIKORITA: kind 152 is not drawn from Brilliant Diamond's files (models/bd0152/"), "{r:?}");
        // a kind of FireRed's own 151 needs no Brilliant Diamond file
        assert!(super::kind_verdict(&facts("PIDGEY", 16, true, 1, 0, false)).is_empty());
        // every fault is named, not only the first
        assert_eq!(super::kind_verdict(&facts("X", 200, false, 0, 1, false)).len(), 4);
    }

    #[test]
    fn a_kind_that_fails_does_not_end_the_run() {
        let foes: Vec<String> = ["A", "B", "C"].iter().map(|s| s.to_string()).collect();
        assert!(matches!(super::next_kind(&foes, 0), super::Next::Another(n) if n == "B"));
        assert!(matches!(super::next_kind(&foes, 1), super::Next::Another(n) if n == "C"));
        assert!(matches!(super::next_kind(&foes, 2), super::Next::Done));
        assert!(matches!(super::next_kind(&foes[..1], 0), super::Next::Done));
        assert!(matches!(super::next_kind(&[], 0), super::Next::Done));
    }

    #[test]
    fn the_report_keeps_its_old_keys_and_gains_results() {
        let results = vec![
            super::KindResult { key: "CHIKORITA".into(), dex: 152, note: "kind CHIKORITA dex 152 model \"m\"".into(), reasons: vec![] },
            super::KindResult { key: "BAYLEEF".into(), dex: 153, note: "kind BAYLEEF dex 153 model \"\"".into(), reasons: vec!["BAYLEEF: the catalog holds no model of it".into(), "BAYLEEF: no model of it is drawn in the battle".into()] },
        ];
        let (proof, failures) = super::kind_report(&results);
        let notes: Vec<&str> = proof["notes"].as_array().unwrap().iter().map(|n| n.as_str().unwrap()).collect();
        assert_eq!(notes, vec!["kind CHIKORITA dex 152 model \"m\"", "kind BAYLEEF dex 153 model \"\""]);
        let rs = proof["results"].as_array().unwrap();
        assert_eq!(rs.len(), 2);
        assert_eq!((rs[0]["key"].as_str(), rs[0]["dex"].as_u64(), rs[0]["pass"].as_bool()), (Some("CHIKORITA"), Some(152), Some(true)));
        assert_eq!((rs[1]["key"].as_str(), rs[1]["pass"].as_bool()), (Some("BAYLEEF"), Some(false)));
        assert_eq!(rs[1]["reasons"].as_array().unwrap().len(), 2);
        assert_eq!(rs[0]["note"].as_str(), Some("kind CHIKORITA dex 152 model \"m\""));
        // the run's failures hold today's text, one line a fault, in the order played
        assert_eq!(failures, vec!["BAYLEEF: the catalog holds no model of it", "BAYLEEF: no model of it is drawn in the battle"]);
        // nothing failed: no failures
        assert!(super::kind_report(&results[..1]).1.is_empty());
    }

    /// C09 (BUG-2636598a): a look's first frame over 50 ms fails only when the process worked through it. MOVE_WILL_O_WISP's first frame at 02041f38,
    /// 73 ms with this process at 0 ms of CPU (the PC 2% busy), waited outside the process; the kit's own part of it was 0.03 ms.
    #[test]
    fn a_slow_first_frame_is_the_kits_only_when_the_process_worked_through_it() {
        assert!(outside_the_kit(0, true, 1, Some(0.)).is_some_and(|why| why.contains("0 ms of CPU")));
        // Three of Windows' clock ticks (about 15.6 ms each) are not over the bar; four are.
        assert!(outside_the_kit(0, true, 1, Some(46.875)).is_some());
        assert_eq!(outside_the_kit(0, true, 1, Some(62.5)), None);
        // A shared material made during a look, worked through, fails on any frame of it.
        assert_eq!(outside_the_kit(1, true, 7, Some(125.)), None);
        assert!(outside_the_kit(1, true, 7, Some(15.625)).is_some());
        // A later frame that built nothing is outside whatever its CPU (the kit made nothing in it).
        assert!(outside_the_kit(0, true, 2, Some(400.)).is_some_and(|why| why.contains("nothing built")));
        // No CPU numbers (not Windows; on Windows the run fails by name): the wall time alone, as before.
        assert_eq!(outside_the_kit(0, true, 1, None), None);
        assert_eq!(outside_the_kit(2, true, 9, None), None);
    }

    /// C09 (BUG-2636598a) at 1.1.0: five first frames of 72 to 456 ms with 0 shared materials made and "pieces made this frame: false" (the PC 100% busy
    /// with test runs beside the game) failed the run: a first frame that built nothing (no material, no pieces) is outside the kit whatever its CPU.
    #[test]
    fn a_first_frame_that_made_no_pieces_and_no_material_is_outside_the_kit() {
        assert!(outside_the_kit(0, false, 1, Some(400.)).is_some_and(|why| why.contains("nothing built")), "a busy PC's CPU is no work of the kit's");
        assert_eq!(outside_the_kit(0, true, 1, Some(400.)), None, "its pieces were made in it and the process worked through it: the kit's");
        assert_eq!(outside_the_kit(1, false, 1, Some(400.)), None, "a material made in it: the kit's");
    }

    /// A run ends only when every still it asked for has been written: the first one not yet back holds the run, in the order asked.
    #[test]
    fn the_run_waits_for_the_first_still_not_yet_written() {
        let shots: Vec<String> = (1..=12).map(|i| format!("looks-ember-onix-0-1-{i}.png")).collect();
        assert_eq!(first_unwritten(&shots, |_| false), Some(&shots[0]));
        assert_eq!(first_unwritten(&shots, |n| n.ends_with("-1.png")), Some(&shots[1]));
        assert_eq!(first_unwritten(&shots, |_| true), None);
        assert_eq!(first_unwritten(&[], |_| false), None);
    }

    /// A run asks for N stills; frames pass, one picture at most per frame is taken; N distinct pictures are taken, in order, whatever the clock
    /// held when the look began (the move's first look can begin long after the move was started: the clock then starts late, and every still is
    /// due at once, the case that wrote one file of twelve).
    #[test]
    fn n_stills_asked_n_pictures_taken_one_a_frame() {
        let times: Vec<f32> = (0..12).map(|i| 0.049 + 0.097 * i as f32).collect();
        for head_start in [0.0f32, 0.5, 18.0] {
            let (mut since, mut done, mut taken_frames) = (head_start, 0usize, Vec::new());
            for frame in 0..400 {
                since += 0.009;
                if still_due(since, &times, done) {
                    taken_frames.push(frame);
                    done += 1;
                }
            }
            assert_eq!(done, 12, "head start {head_start}: {done} of 12 stills taken");
            assert!(taken_frames.windows(2).all(|w| w[1] > w[0]), "head start {head_start}: two stills in one frame {taken_frames:?}");
        }
    }
}

/// Where the two Pokemon of a sheet's still stand in the picture, as fractions of it (left, top, right, bottom): the box round both
/// models, feet to head and a little to each side, as the scene camera sees them now. The sheet tool crops its still to this (a
/// still written as `<name>.png` gets `<name>.png.box`). None when the camera or a model is not there.
fn pair_box(view: &Query<(&Camera, &GlobalTransform), With<super::SceneCamera>>, characters: &Query<(&models::Character, &Transform, &Visibility)>, catalog: Option<&models::Catalog>, sides: [usize; 2]) -> Option<[f32; 4]> {
    let (camera, at) = view.single().ok()?;
    let (mut lo, mut hi) = (Vec2::splat(f32::MAX), Vec2::splat(f32::MIN));
    for (ch, tr, _) in characters {
        if !ch.ready || !ch.battle_side().is_some_and(|s| sides.contains(&s)) {
            continue;
        }
        let h = catalog.map_or(0.7, |c| c.height(&ch.key)).max(0.3);
        let (feet, wide) = (tr.translation, Vec3::X * 0.4 * h);
        for p in [feet - wide, feet + wide, feet + Vec3::Y * h - wide, feet + Vec3::Y * h + wide] {
            if let Some(n) = camera.world_to_ndc(at, p) {
                let uv = Vec2::new((n.x + 1.) * 0.5, (1. - n.y) * 0.5);
                lo = lo.min(uv);
                hi = hi.max(uv);
            }
        }
    }
    (lo.x < hi.x && lo.y < hi.y && lo.is_finite() && hi.is_finite()).then(|| [lo.x.clamp(0., 1.), lo.y.clamp(0., 1.), hi.x.clamp(0., 1.), hi.y.clamp(0., 1.)])
}

/// Every move the game ships (FireRed's and the added ones): the ids the rows must cover.
fn looks_ids() -> Vec<String> {
    let table = firered_native_prototype::battle::modern_table();
    let mut v: Vec<String> = table["moves"].as_object().into_iter().flatten().map(|(k, _)| k.clone()).collect();
    v.extend(table["added_moves"].as_object().into_iter().flatten().map(|(k, _)| k.clone()));
    v
}

/// A group of frames' (wall ms, process CPU ms, PC busy %) as the result file says them: the count, then the median and the worst of each over
/// the frames that have it (null when none has: an empty group is said as empty, never as 0).
fn cost_stats(frames: &[(f32, f32, Option<f32>)]) -> serde_json::Value {
    let of = |v: Vec<f32>| {
        let mut v = v;
        v.sort_by(f32::total_cmp);
        serde_json::json!({"frames": v.len(), "median": v.get(v.len() / 2), "worst": v.last()})
    };
    serde_json::json!({
        "frames": frames.len(),
        "wall_ms": of(frames.iter().map(|f| f.0).collect()),
        "process_cpu_ms": of(frames.iter().map(|f| f.1).collect()),
        "pc_busy_percent": of(frames.iter().filter_map(|f| f.2).collect()),
    })
}

/// The time of the frame just ended, when it is a frame of a look with one: the frame after a still's hold has none.
fn look_frame_ms(look: bool, frame_ms: Option<f32>) -> Option<f32> {
    frame_ms.filter(|_| look)
}

#[allow(clippy::too_many_arguments)]
pub(super) fn drive(
    mut c: Commands,
    mut sm: ResMut<LooksSmoke>,
    mut keys: ResMut<ButtonInput<KeyCode>>,
    mut s: ResMut<Simulation>,
    mut session: ResMut<persistence::Session>,
    mut field: ResMut<field_screen::Field>,
    mut battle: ResMut<battle_screen::Screen>,
    mut director: ResMut<battle_director::Director>,
    mut time: ResMut<Time<Virtual>>,
    sound: Res<super::sound_device::SoundPlayer>,
    parts: Query<(), (Or<(With<move_look::LookPart>, With<super::made_play::MadeSprite>)>, Without<super::made_play::InWorld>)>,
    characters: Query<(&models::Character, &Transform, &Visibility)>,
    tint: Query<&Visibility, With<move_screen::TintQuad>>,
    (mats, draw, stars, view, catalog, boards, uploads, mips, asked): (Res<super::move_kit::Materials>, Res<move_look::DrawStats>, Query<(), With<super::shiny_sparkle::BattleStar>>, Query<(&Camera, &GlobalTransform), With<super::SceneCamera>>, Option<Res<models::Catalog>>, Query<&super::battle_stage::BattleBoard>, Res<super::gpu_uploads::GpuUploads>, Option<Res<super::letsgo_material::MipWork>>, Query<(), With<crate::flat_check::PendingShot>>),
    mut exit: MessageWriter<AppExit>,
    loading: super::smoke_clock::Loading,
) {
    let Some(path) = sm.result.clone() else { return };
    let sm = &mut *sm;
    if sm.done {
        return;
    }
    // A still asked for is being taken: the script holds, as the game's clock does (smoke_clock::hold_for_stills); the held frames are
    // no frame's time.
    if !asked.is_empty() {
        sm.last_drive = None;
        sm.last_cost = None;
        return;
    }
    // The frame bounds count the game's own frames: a frame with files or people still loading is not one (smoke_clock.rs, D-946).
    if !sm.clock.counts(loading.pending(), "scene files and people") {
        return;
    }
    sm.frames = sm.clock.counted;
    sm.phase_frames += 1;
    // The frame just ended, timed from this check's own run to its run a frame later: its wall time, and its CPU and the PC's from Windows.
    // (Time<Real>'s delta is the gap between the render world's present instants, bevy_render 0.17.3 renderer/mod.rs 108-110, read by bevy_time
    // 0.17.3 lib.rs 154-171.) With pipelined rendering this main-world time still holds the wait at extract for the render world's frame before
    // (pipelined_rendering.rs 183-197): a slow present shows here too, and the frame's line says what the render world and the PC did beside it.
    let now = std::time::Instant::now();
    let frame_ms = sm.last_drive.map(|t| (now - t).as_secs_f32() * 1000.);
    let frame_from = sm.last_drive;
    sm.last_drive = Some(now);
    let cost_now = read_cost();
    if cfg!(windows) && cost_now.is_none() && !sm.failures.iter().any(|f| f.starts_with("Windows gave no CPU times")) {
        sm.failures.push("Windows gave no CPU times (GetProcessTimes or GetSystemTimes failed): a slow frame cannot be named".into());
    }
    let cost = sm.last_cost.zip(cost_now).map(|(before, now)| cost_between(before, now));
    sm.last_cost = cost_now;
    sm.tasks_played = director.player.tasks_played.clone();
    sm.tasks_inexact = director.player.tasks_inexact;
    sm.tasks_not_ours = director.player.tasks_not_ours;
    sm.made_now = mats.made;
    sm.missing = sound.sounds.missing_sounds().len() as u32;
    sm.installed = sound.sounds.has_files();
    keys.release(KeyCode::Digit1);
    keys.release(KeyCode::Space);
    let finish = |sm: &mut LooksSmoke, session: &persistence::Session, exit: &mut MessageWriter<AppExit>| {
        for (slow, i, from, to) in std::mem::take(&mut sm.beside) {
            let line = if slow { &mut sm.slow[i] } else { &mut sm.outside[i] };
            line.push_str(&format!("; {}", super::stutter_smoke::machine_beside(from, to)));
        }
        let mut failures = sm.failures.clone();
        let (kind_json, kind_failures) = kind_report(&sm.kind_results);
        failures.extend(kind_failures);
        if sm.kind_proof && sm.kind_results.len() < sm.foes.len() && !sm.failures.is_empty() {
            failures.push(format!("kinds not played: {}", kinds_left(sm)));
        }
        if !session.error.is_empty() {
            failures.push(format!("the game said: {}", session.error));
        }
        if sm.phase == Phase::Moves && sm.made_now != sm.made_start {
            failures.push(format!("{} shared materials were made while looks played (the battle's start must make every one)", sm.made_now - sm.made_start));
        }
        if !sm.slow.is_empty() {
            failures.push(format!("{} frames over {SLOW_FRAME_MS} ms during a look, the first: {}", sm.slow.len(), sm.slow[0]));
        }
        if sm.shiny && (sm.sparkle_frames == 0 || sm.stars_max == 0) {
            failures.push(format!("the shiny foe's sparkle drew nothing (frames {}, most stars {})", sm.sparkle_frames, sm.stars_max));
        }
        if !sm.pictures && !sm.shiny && !sm.size_proof && !sm.kind_proof && sm.real_look.is_none() {
            failures.push("the real turn (the key, the engine, the director) showed no look".into());
        }
        if !sm.pictures && !sm.shiny && !sm.size_proof && !sm.kind_proof && sm.at < sm.moves.len() {
            failures.push(format!("stopped after {} of {} moves", sm.at, sm.moves.len()));
        }
        if let Some(id) = sm.modern.clone() {
            if sm.real_look.as_deref() != Some(id.as_str()) {
                failures.push(format!("the real turn of {id} under MODERN BATTLES showed {:?}, not its look", sm.real_look));
            }
        }
        let passed = failures.is_empty();
        let frame_stats = {
            let mut v = sm.frame_ms.clone();
            v.sort_by(f32::total_cmp);
            let at = |q: f32| v.get(((v.len() as f32 * q) as usize).min(v.len().saturating_sub(1))).copied().unwrap_or(0.);
            serde_json::json!({"frames": v.len(), "mean": if v.is_empty() { 0. } else { v.iter().sum::<f32>() / v.len() as f32 }, "p50": at(0.5), "p95": at(0.95), "p99": at(0.99), "max": at(1.)})
        };
        let json = serde_json::json!({
            "passed": passed,
            "moves_played": sm.at,
            "moves": sm.moves.len(),
            "recipes": sm.recipes,
            "looks_drawn": sm.drawn,
            "sound_cues_asked": sm.cues_total,
            "screen_tasks_played": sm.tasks_played,
            "screen_tasks_inexact": sm.tasks_inexact,
            "screen_tasks_not_ours": sm.tasks_not_ours,
            "sound_set_installed": sm.installed,
            "sound_files_missing": sm.missing,
            "cases_played": sm.kinds_played,
            "slow_frames": sm.slow,
            "stalls_outside_the_kit": sm.outside,
            "materials_made_during_looks": sm.made_now.saturating_sub(sm.made_start),
            "worst_frame_ms_of_a_look": sm.worst_ms.values().cloned().fold(0., f32::max),
            "frame_times_while_a_look_played_ms": frame_stats,
            "first_frames_of_looks": cost_stats(&sm.first_frames),
            "other_frames_of_looks": cost_stats(&sm.other_frames),
            "dense_emitters_asked": move_look::DENSE_ASKED.load(std::sync::atomic::Ordering::Relaxed),
            "dense_emitters_made": move_look::DENSE_MADE.load(std::sync::atomic::Ordering::Relaxed),
            "double_battle": sm.double,
            "worst_frame_ms_by_move": if sm.pictures { serde_json::json!(sm.worst_ms) } else { serde_json::Value::Null },
            "real_turn_look": sm.real_look,
            "models_checked_on_their_spots": sm.models_checked,
            "pictures": sm.shots,
            "kind_proof": if sm.kind_proof { kind_json } else { serde_json::Value::Null },
            "size_proof": if sm.size_proof { serde_json::json!({"notes": sm.shiny_notes}) } else { serde_json::Value::Null },
            "shiny_proof": if sm.shiny { serde_json::json!({"notes": sm.shiny_notes, "sparkle_frames": sm.sparkle_frames, "most_stars_at_once": sm.stars_max}) } else { serde_json::Value::Null },
            "failures": failures,
            "frames": sm.frames,
            "commit_mb": sm.commit,
        });
        let _ = crate::smoke_report::write(&path, serde_json::to_string_pretty(&json).unwrap_or_default());
        println!("battle looks smoke: {} ({} moves, recipes {:?})", if passed { "PASS" } else { "FAIL" }, sm.at, sm.recipes);
        sm.done = true;
        exit.write(if passed { AppExit::Success } else { AppExit::error() });
    };
    // A kinds run (several kinds in one game): a kind that runs out of time in its battle is that kind's fault and the next kind is played.
    if sm.kind_proof && sm.foes.len() > 1 && sm.phase == Phase::Opening && sm.phase_frames > 6000 && sm.frames <= 400_000 + 3_000 * sm.foes.len() as u32 {
        let reason = format!(
            "ran out of time in the battle: active {} choosing {} waiting for a button {} lines {:?}",
            battle.active, director.player.choosing(), director.waiting_for_button(), director.player.shown
        );
        if !kind_gives_up(sm, &mut battle, reason.clone()) {
            sm.failures.push(format!("{}: {reason}", firered_native_prototype::battle::kind_key_of(&sm.foe)));
            finish(sm, &session, &mut exit);
        }
        return;
    }
    if sm.frames > 400_000 + 3_000 * sm.foes.len() as u32 || (sm.phase != Phase::Moves && sm.phase_frames > 6000) {
        sm.failures.push(format!(
            "ran out of time in {:?} at move {}: battle active {} choosing {} waiting for a button {} lines {:?}",
            sm.phase, sm.at, battle.active, director.player.choosing(), director.waiting_for_button(), director.player.shown
        ));
        finish(sm, &session, &mut exit);
        return;
    }
    // A page FireRed's text waits on is passed by a press, one every eight frames.
    if director.waiting_for_button() && sm.frames % 8 == 0 {
        keys.press(KeyCode::Space);
    }
    if sm.frames % 600 == 0 {
        println!("battle looks smoke: frame {} phase {:?} move {}/{}", sm.frames, sm.phase, sm.at, sm.moves.len());
    }
    match sm.phase {
        Phase::Starter => {
            if session.state.party.is_empty() {
                if sm.frames > 10 {
                    keys.press(KeyCode::Digit1);
                }
                return;
            }
            {
                let mut rules = if sm.modern.is_some() { firered_native_prototype::core::Rules::modern() } else { firered_native_prototype::core::Rules::firered() };
                // `--battle-looks-scenes full|plain|off`: the O2 strips (MO-26); without it the run is FireRed's own (PLAIN).
                let args: Vec<String> = std::env::args().collect();
                if let Some(v) = args.iter().position(|a| a == "--battle-looks-scenes").and_then(|i| args.get(i + 1)) {
                    rules.battle_scenes = Some(match v.as_str() { "full" => 0, "off" => 2, _ => 1 });
                }
                session.state.rules = Some(rules);
                session.follow_rules();
                let persistence::Session { data, state, .. } = &mut *session;
                if let Some(m) = state.party.first_mut() {
                    m.set_moves(data, data.initial_moves(m.species, m.level));
                    if let Some(id) = sm.modern.clone() {
                        match data.ids.get(&id) {
                            Some(n) => m.set_moves(data, [*n, 0, 0, 0]),
                            None => sm.failures.push(format!("{id} is not a move of the game's data")),
                        }
                    }
                }
            }
            // `--battle-looks-at MAP:X:Y`: where the battle is fought (a place with no clear strip of ground gets the far stage).
            let args: Vec<String> = std::env::args().collect();
            let (at_map, at_cell) = args
                .iter()
                .position(|a| a == "--battle-looks-at")
                .and_then(|i| args.get(i + 1))
                .and_then(|v| {
                    let mut p = v.split(':');
                    Some((p.next()?.to_string(), Cell(p.next()?.parse().ok()?, p.next()?.parse().ok()?)))
                })
                .unwrap_or(("route1".to_string(), Cell(10, 6)));
            s.place(&at_map, at_cell, None);
            if sm.shiny {
                // The lead is a shiny one (its OT id equals its personality: the shiny value is 0).
                let persistence::Session { data, state, .. } = &mut *session;
                if let Some(m) = state.party.first_mut() {
                    m.ot_id = m.personality;
                    let key = models::mon_key(data, m);
                    sm.shiny_notes.push(format!("lead {} shiny {} drawn as {key}", m.species, m.is_shiny()));
                }
                sm.phase = Phase::Team;
            } else {
                sm.phase = Phase::Begin;
            }
            sm.phase_frames = 0;
        }
        Phase::Team => {
            // The POKEMON screen with the shiny lead: opened with T, a still, closed with Esc.
            match sm.phase_frames {
                1 => keys.press(KeyCode::KeyT),
                140 => {
                    let name = "shiny-team.png".to_string();
                    crate::flat_check::shoot(&mut c, path.with_file_name(&name));
                    sm.shots.push(name);
                }
                200 => keys.press(KeyCode::Escape),
                260 => {
                    sm.phase = Phase::Begin;
                    sm.phase_frames = 0;
                }
                _ => {}
            }
        }
        Phase::Begin => {
            // A battle that will not end after the end was asked ends the run, naming the kinds not yet played (none is skipped silently).
            if sm.kind_proof && sm.kind_at > 0 && battle.active && sm.phase_frames > 600 {
                sm.failures.push(format!("the battle of the kind before {} would not end", sm.foe));
                finish(sm, &session, &mut exit);
                return;
            }
            if battle.active || !director.player.idle_or_done() || sm.phase_frames < 20 {
                return;
            }
            let foe = sm.foe.clone();
            // A picture run's pair of kinds: the lead is the kind asked for (a new one of level 5 in the first place).
            if let Some(lead) = sm.lead.clone() {
                let persistence::Session { data, state, .. } = &mut *session;
                match firered_native_prototype::encounter::create_land_mon(data, state, &lead, sm.level.unwrap_or(5)) {
                    Ok(m) => state.party[0] = m,
                    Err(e) => {
                        sm.failures.push(format!("no lead {lead}: {e}"));
                        finish(sm, &session, &mut exit);
                        return;
                    }
                }
            }
            if sm.double {
                // A double battle: the player's two (the lead and a PIKACHU), the trainer's pair; the kinds drawn are the asked ones.
                {
                    use firered_native_prototype::core::{OtId, Pokemon};
                    let persistence::Session { data, state, .. } = &mut *session;
                    let tackle = data.ids["MOVE_TACKLE"];
                    let kinds = [data.ids.get(&format!("SPECIES_{}", sm.lead.clone().unwrap_or_else(|| "CHARMANDER".into()))).copied().unwrap_or(4), 25];
                    let team: Result<Vec<Pokemon>, String> = kinds
                        .iter()
                        .map(|k| {
                            let mut m = Pokemon::create(data, &mut state.rng, *k, 80, 31, Some(0), OtId::Player, state.trainer_id)?;
                            m.moves = [tackle, 0, 0, 0];
                            m.pp = [35, 0, 0, 0];
                            Ok(m)
                        })
                        .collect();
                    match team {
                        Ok(team) => state.party = team,
                        Err(e) => {
                            sm.failures.push(format!("the double battle's team could not be made: {e}"));
                            finish(sm, &session, &mut exit);
                            return;
                        }
                    }
                }
                if let Err(e) = field_screen::begin_double_battle_for_smoke(484, &mut field, &mut s, &mut session, &mut battle) {
                    sm.failures.push(format!("the double battle did not start: {e}"));
                    finish(sm, &session, &mut exit);
                    return;
                }
                for b in [1usize, 3] {
                    if let Some(m) = battle.battle.mons.get_mut(b) {
                        m.hp = 500;
                        m.stats[0] = 500;
                        m.stats[1] = 1;
                        m.stats[3] = 1;
                        if foe != "CATERPIE" {
                            m.name = foe.clone();
                        }
                    }
                }
                if let Some(m) = battle.battle.mons.get_mut(2) {
                    m.name = "PIKACHU".into();
                }
                sm.phase = Phase::Opening;
                sm.phase_frames = 0;
                return;
            }
            let made = if sm.shiny {
                let persistence::Session { data, state, .. } = &mut *session;
                match firered_native_prototype::encounter::create_land_mon(data, state, "PIDGEY", 3) {
                    Ok(mut m) => {
                        m.ot_id = m.personality;
                        Some(m)
                    }
                    Err(e) => {
                        sm.failures.push(format!("no shiny foe: {e}"));
                        finish(sm, &session, &mut exit);
                        return;
                    }
                }
            } else if sm.size_proof {
                // SZ-8: the wild Pokemon the spawner makes (create_land_mon), with the scalar 250 (XL) the roll can give.
                let persistence::Session { data, state, .. } = &mut *session;
                match firered_native_prototype::encounter::create_land_mon(data, state, "PIDGEY", 3) {
                    Ok(mut m) => {
                        m.size = 250;
                        Some(m)
                    }
                    Err(e) => {
                        sm.failures.push(format!("no wild foe: {e}"));
                        finish(sm, &session, &mut exit);
                        return;
                    }
                }
            } else if sm.kind_proof {
                // D-1170: the kind the game makes (UNOWN by its chamber's generator, which create_land_mon refuses).
                let persistence::Session { data, state, .. } = &mut *session;
                match firered_native_prototype::encounter::create_kind_proof_mon(data, state, &foe, sm.level.unwrap_or(3)) {
                    Ok(m) => Some(m),
                    Err(e) => {
                        if !kind_gives_up(sm, &mut battle, format!("no wild foe {foe}: {e}")) {
                            sm.failures.push(format!("no wild foe {foe}: {e}"));
                            finish(sm, &session, &mut exit);
                        }
                        return;
                    }
                }
            } else {
                None
            };
            let foe = if sm.shiny || sm.size_proof { "PIDGEY".to_string() } else { foe };
            if let Err(e) = field_screen::begin_wild_battle_as(&foe, sm.level.unwrap_or(3), 0, firered_native_prototype::battle::Ghost::None, made, &mut field, &mut s, &mut session, &mut battle) {
                if !kind_gives_up(sm, &mut battle, format!("the battle did not start: {e}")) {
                    sm.failures.push(format!("the battle did not start: {e}"));
                    finish(sm, &session, &mut exit);
                }
                return;
            }
            // A foe that lasts and does not hurt: the run is about the looks.
            let b = &mut battle.battle;
            b.mons[1].hp = 500;
            b.mons[1].stats[0] = 500;
            b.mons[1].stats[1] = 1;
            b.mons[1].stats[3] = 1;
            sm.phase = Phase::Opening;
            sm.phase_frames = 0;
        }
        Phase::Opening => {
            if sm.size_proof {
                // The foe is out and the buttons are up: one still, then the facts, then the proof is over.
                if director.player.choosing() && battle.active {
                    if sm.shiny_stills == 0 {
                        let name = "size-battle.png".to_string();
                        crate::flat_check::shoot(&mut c, path.with_file_name(&name));
                        sm.shots.push(name);
                        sm.shiny_stills = 1;
                        sm.phase_frames = 0;
                    } else if sm.phase_frames > 60 {
                        let foe = &battle.battle.mons[1];
                        let factor = firered_native_prototype::size::factor(foe.size);
                        sm.shiny_notes.push(format!("wild foe {} scalar {} class {:?} drawn {:.3} times", foe.species, foe.size, firered_native_prototype::size::Class::of(foe.size), factor));
                        if foe.size != 250 || (factor - 1.19).abs() > 0.01 {
                            sm.failures.push(format!("the foe is not the XL it was made (scalar {})", foe.size));
                        }
                        finish(sm, &session, &mut exit);
                    }
                }
                return;
            }
            if sm.kind_proof {
                // D-1164: the foe is out and the buttons are up: the foe's model is drawn, not FireRed's picture; one still; then the facts.
                if director.player.choosing() && battle.active {
                    if sm.shiny_stills == 0 {
                        let name = format!("kind-{}.png", firered_native_prototype::battle::kind_key_of(&sm.foe));
                        crate::flat_check::shoot(&mut c, path.with_file_name(&name));
                        sm.shots.push(name);
                        sm.shiny_stills = 1;
                        sm.phase_frames = 0;
                    } else if sm.phase_frames > 90 {
                        let foe = &battle.battle.mons[1];
                        // The key the game draws it with: DEOXYS is FireRed's ATTACK Forme (deoxys_attack), an UNOWN has its letter's.
                        let key = foe.model_key();
                        let held = catalog.as_deref().is_some_and(|c| c.has(&key));
                        let file = if held { catalog.as_deref().map(|c| c.path(&key)).unwrap_or_default() } else { String::new() };
                        let drawn = characters.iter().filter(|(ch, _, v)| ch.key == key && **v != Visibility::Hidden).count();
                        let picture = boards.iter().filter(|b| b.key() == key).count();
                        let dex = catalog.as_deref().map_or(0, |c| c.dex(&key));
                        let from_bd = file.contains("/bd") || file.starts_with("bd");
                        let note = format!("kind {key} dex {dex} model {file:?} model drawn {drawn} FireRed picture drawn {picture} from Brilliant Diamond {from_bd}");
                        sm.shiny_notes.push(note.clone());
                        let reasons = kind_verdict(&KindFacts { key: key.clone(), dex, file: file.clone(), held, drawn, picture, from_bd });
                        sm.kind_results.push(KindResult { key, dex, note, reasons });
                        if kind_advance(sm, &mut battle) {
                            return;
                        }
                        finish(sm, &session, &mut exit);
                    }
                }
                return;
            }
            if sm.shiny {
                // The sparkle: stills while it plays, then the proof is over.
                if let Some((_, frame)) = director.player.sparkle {
                    sm.sparkle_frames += 1;
                    sm.stars_max = sm.stars_max.max(stars.iter().count());
                    for (i, at) in [10.0f32, 22.0, 34.0].into_iter().enumerate() {
                        if sm.shiny_stills as usize == i && frame >= at {
                            let name = format!("shiny-sparkle-{}.png", i + 1);
                            crate::flat_check::shoot(&mut c, path.with_file_name(&name));
                            sm.shots.push(name);
                            sm.shiny_stills += 1;
                        }
                    }
                } else if sm.sparkle_frames > 0 {
                    sm.shiny_notes.push(format!("sparkle played {} frames, most stars {}", sm.sparkle_frames, sm.stars_max));
                    finish(sm, &session, &mut exit);
                }
                return;
            }
            // The opening plays at the game's own time; then the buttons.
            if director.player.choosing() && battle.active {
                if sm.double {
                    // A double battle's choices take two commands and a target each: its look is played from its events, as the
                    // moves are (the single battle's real turn already proved the path from the key).
                    sm.real_look = Some("(a double battle: events only)".into());
                    time.set_relative_speed(if sm.sheet || !sm.when.is_empty() || !sm.times.is_empty() { 1. } else if sm.pictures { 0.15 } else { 6. });
                    sm.made_start = mats.made;
                    sm.made_seen = mats.made;
                    sm.phase = Phase::Moves;
                } else {
                    keys.press(KeyCode::Digit1);
                    sm.phase = Phase::Real;
                }
                sm.phase_frames = 0;
            }
        }
        Phase::Real => {
            // The real turn: the key's move through the engine and the director; the look it shows is recorded.
            if let Some(l) = &director.player.look {
                sm.real_look.get_or_insert_with(|| l.move_id.clone());
            }
            if sm.phase_frames > 6000 {
                sm.failures.push("the real turn never came back to the buttons".into());
                finish(sm, &session, &mut exit);
            } else if sm.phase_frames > 5 && director.player.choosing() {
                // The moves run fast (a look is read from the director's own clock, not the real one); the pictures, slow.
                let scene_run = sm.moves.iter().any(|m| m.0.starts_with(move_looks::MEGA_SCENE));
                time.set_relative_speed(if sm.sheet || !sm.when.is_empty() || !sm.times.is_empty() { 1. } else if sm.pictures && scene_run { 0.4 } else if sm.pictures { 0.15 } else { 6. });
                // From here no shared material may be made: the battle's start made every one the rows can ask for.
                sm.made_start = mats.made;
                sm.made_seen = mats.made;
                sm.phase = Phase::Moves;
                sm.phase_frames = 0;
            }
        }
        Phase::Moves => {
            if !sm.first_draw.done(&uploads, mips.is_some_and(|m| m.0 > 0)) {
                return;
            }
            if sm.commit_at != Some(sm.at) {
                sm.commit_at = Some(sm.at);
                let after = sm.at.checked_sub(1).and_then(|i| sm.moves.get(i)).map_or_else(|| "start".to_string(), |m| m.0.clone());
                let mb = commit_mb();
                println!("battle looks smoke: commit {} MB after {after}", mb.map_or_else(|| "?".to_string(), |v| v.to_string()));
                sm.commit.push((after, mb));
            }
            if sm.at >= sm.moves.len() {
                // A still asked for is on disk before the run ends: the capture comes back from the render side some frames after it is asked
                // for, and the exit used to take the ones still on their way with it (11 of 12 stills of a timed run were listed, never written).
                if first_unwritten(&sm.shots, |name| super::flat_check::capture_recorded(&path.with_file_name(name))).is_some() {
                    return;
                }
                finish(sm, &session, &mut exit);
                return;
            }
            let (id, class, at_self) = sm.moves[sm.at].clone();
            // A sheet shoots the player's own Pokemon using the move (the near one); the checks alternate the side.
            let side = sm.user.unwrap_or(if sm.sheet { 0 } else { sm.at % 2 });
            // A status condition's own look (`STATUS_BRN`, `_PSN`, `_PRZ`, `_SLP`, `_FRZ`, `_CNF`, `_INF`, `_CRS`, `_NMR`): the engine's event, played on the side.
            if let Some(key) = id.strip_prefix("STATUS_") {
                if !sm.injected {
                    if !director.player.choosing() {
                        return;
                    }
                    let event = match key {
                        "BRN" => ShowEvent::StatusAnimation { side: side as u8, status: 1 << 4 },
                        "PSN" => ShowEvent::StatusAnimation { side: side as u8, status: 1 << 3 },
                        "PRZ" => ShowEvent::StatusAnimation { side: side as u8, status: 1 << 6 },
                        "FRZ" => ShowEvent::StatusAnimation { side: side as u8, status: 1 << 5 },
                        "SLP" => ShowEvent::StatusAnimation { side: side as u8, status: 1 },
                        "INF" => ShowEvent::Status2Animation { side: side as u8, status2: 1 << 16 },
                        "CRS" => ShowEvent::Status2Animation { side: side as u8, status2: 1 << 28 },
                        "NMR" => ShowEvent::Status2Animation { side: side as u8, status2: 1 << 27 },
                        // `STATUS_TRAP_WRAP` ...: a trapped turn, the trapping move's own animation (BattleScript_WrapTurnDmg).
                        k if k.starts_with("TRAP_") => ShowEvent::PlayAnimation { side: side as u8, anim: format!("B_ANIM_TURN_TRAP:MOVE_{}", &k[5..]), arg: 0 },
                        _ => ShowEvent::Status2Animation { side: side as u8, status2: 1 },
                    };
                    let mut beats = battle_director::turn_beats(&[event], false, "", true);
                    beats.retain(|b| !matches!(b, battle_director::Beat::Choose));
                    beats.push(battle_director::Beat::Choose);
                    director.player.chosen(beats);
                    sm.injected = true;
                    sm.move_frames = 0;
                    sm.stills = 0;
                    return;
                }
                sm.move_frames += 1;
                let status = director.player.look.clone();
                if let Some(st) = &status {
                    if sm.pictures {
                        director.player.view = Some(battle_director::View::Main);
                        if sm.stills == 0 && st.t >= 0.45 * st.length {
                            let name = format!("looks-{}-{}-{}-1-1.png", id.to_lowercase(), sm.foe.to_lowercase(), side);
                            crate::flat_check::shoot(&mut c, path.with_file_name(&name));
                            sm.shots.push(name);
                            sm.stills = 1;
                        }
                    }
                    sm.frame_ms.extend(frame_ms);
                } else if sm.move_frames > 12 && director.player.choosing() {
                    if sm.stills == 0 {
                        sm.failures.push(format!("{id}: no status look was played"));
                    }
                    sm.at += 1;
                    sm.injected = false;
                    sm.sub = 0;
                } else if sm.move_frames > STUCK_FRAMES {
                    sm.failures.push(format!("{id}: its look did not end"));
                    sm.at += 1;
                    sm.injected = false;
                    sm.sub = 0;
                    director.player.begin(vec![battle_director::Beat::Choose]);
                }
                return;
            }
            // A Mega Evolution's scene (`MEGA:charizard_mega_x`) is played from the engine's own event, as the director gets it.
            let scene = id.strip_prefix(move_looks::MEGA_SCENE);
            let Some(row) = scene.map_or_else(|| move_looks::looks().row_for(&id, false), move_looks::mega_scene) else {
                sm.failures.push(format!("{id}: no row"));
                sm.at += 1;
                return;
            };
            // What this move is played as, in turn: its plain look; a move with no effect (only the line); a multi-hit move
            // (one look for each hit the engine reports); a two-turn move's two turns; and, for one move in sixty-seven, a look
            // cut off by the battle ending. A picture run plays the plain look only.
            let mut kinds = vec![Kind::Plain];
            // A picture run plays a two-turn move's two turns or a multi-hit move's hits (the stills are taken in each look), else the plain look.
            if sm.pictures && row.two_turn {
                kinds = vec![Kind::TwoTurn];
            } else if sm.pictures && row.multi {
                kinds = vec![Kind::Multi];
            }
            if !sm.pictures {
                kinds.push(Kind::NoEffect);
                if row.multi {
                    kinds.push(Kind::Multi);
                }
                if row.two_turn {
                    kinds.push(Kind::TwoTurn);
                }
                if sm.at % 67 == 0 {
                    kinds.push(Kind::Cut);
                }
            }
            let Some(kind) = kinds.get(usize::from(sm.sub)).copied() else {
                sm.at += 1;
                sm.sub = 0;
                return;
            };
            if !sm.injected {
                if !director.player.choosing() {
                    return;
                }
                if row.length_secs() > move_looks::MAX_LOOK_SECS {
                    sm.failures.push(format!("{id}: its look runs {:.2} s", row.length_secs()));
                }
                let mega = scene.map(|key| ShowEvent::MegaEvolve { side: side as u8, key: key.to_string(), shiny: false });
                // A stat change's look (`STAT_UP_ATK`, `STAT_DOWN2_SPD`, `STAT_UP_ALL`): the engine's own event for it, played on the side.
                let stat_event = || {
                    let rest = id.strip_prefix("STAT_").unwrap_or("");
                    let (way, word) = rest.split_once('_').unwrap_or(("UP", "ALL"));
                    let stat = move_looks::STAT_WORDS.iter().position(|w| *w == word);
                    ShowEvent::PlayStatChangeAnimation { side: side as u8, stats: stat.map_or(vec![1, 2], |s| vec![s as u8 + 1]), down: way.starts_with("DOWN"), by_two: way.ends_with('2'), multiple: stat.is_none(), plays: true }
                };
                let event = |charging: bool, plays: bool, turn: u8| {
                    if move_looks::is_stat_look(&id) {
                        stat_event()
                    } else {
                        ShowEvent::AttackAnimation { side: side as u8, target: (side ^ 1) as u8, move_id: id.clone(), class, at_self, plays, charging, turn }
                    }
                };
                let events = match kind {
                    Kind::Plain | Kind::Cut if mega.is_some() => mega.into_iter().collect(),
                    Kind::Plain | Kind::Cut => vec![event(false, true, 0)],
                    Kind::NoEffect => vec![event(false, false, 0)],
                    // The engine counts a multi-hit move's animations up from 0; a two-turn move's charge is 0 and its release 1.
                    Kind::Multi => (0..3).map(|n| event(false, true, n)).collect(),
                    Kind::TwoTurn => vec![event(true, true, 0), event(false, true, 1)],
                };
                // A picture run shows the move's own words in the box (FireRed's "<name> used <MOVE>!"), not the real turn's last line.
                let mut events = events;
                if sm.pictures && says_words(kind) && !move_looks::is_stat_look(&id) && scene.is_none() {
                    let user = battle.battle.mons.get(side).map_or_else(String::new, |m| if side == 1 { format!("Wild {}", m.name) } else { m.name.clone() });
                    let words = id.trim_start_matches("MOVE_").replace('_', " ");
                    events.insert(0, ShowEvent::Line { text: format!("{user} used {words}!"), id: None });
                }
                if kind == Kind::Plain {
                    *sm.recipes.entry(row.recipe.clone()).or_default() += 1;
                }
                *sm.kinds_played.entry(kind.word().to_string()).or_default() += 1;
                let mut beats = battle_director::turn_beats(&events, false, "", true);
                beats.retain(|b| !matches!(b, battle_director::Beat::Choose));
                beats.push(battle_director::Beat::Choose);
                director.player.chosen(beats);
                for (ch, tr, _) in &characters {
                    if let Some(i) = ch.battle_side().filter(|_| ch.ready) {
                        sm.rest_scale[i] = tr.scale.x;
                    }
                }
                sm.injected = true;
                (sm.move_frames, sm.parts_max, sm.max_t, sm.settle, sm.stills, sm.move_worst, sm.look_frame) = (0, 0, 0., 0, 0, 0., 0);
                sm.serials.clear();
                sm.charge_flags.clear();
                (sm.since, sm.times_done) = (0., 0);
                return;
            }
            sm.move_frames += 1;
            sm.since += time.delta_secs();
            let mut force_main = false;
            if let Some(ms) = look_frame_ms(director.player.look.is_some(), frame_ms) {
                sm.frame_ms.push(ms);
                sm.move_worst = sm.move_worst.max(ms);
                sm.look_frame += 1;
                let made = mats.made - sm.made_seen;
                sm.made_seen = mats.made;
                if let Some((cpu_ms, pc_busy)) = cost {
                    (if sm.look_frame == 1 { &mut sm.first_frames } else { &mut sm.other_frames }).push((ms, cpu_ms, pc_busy));
                }
                if ms > SLOW_FRAME_MS && !sm.pictures {
                    // Built something in this frame (a shared material, or the look's pieces on its first frame) and worked through it: it
                    // fails. Otherwise the stall is outside the kit, reported with why and not failed (`outside_the_kit`).
                    // `cost` is None only on the run's first frame (no reading before it), which never has a look, or after the named failure above.
                    let outside = outside_the_kit(made, draw.spawned, sm.look_frame, cost.map(|(cpu_ms, _)| cpu_ms));
                    let spent = match cost {
                        Some((cpu_ms, Some(pc_busy))) => format!("; this process used {cpu_ms:.0} ms of CPU in it, the whole PC was {pc_busy:.0}% busy (both in Windows' clock ticks, about 15.6 ms)"),
                        Some((cpu_ms, None)) => format!("; this process used {cpu_ms:.0} ms of CPU in it (in Windows' clock ticks, about 15.6 ms)"),
                        None => String::new(),
                    };
                    let line = format!(
                        "{id} frame {} of its look: {ms:.0} ms (the kit's own part of it {:.2} ms; {made} shared materials made, {} parts, {} drawn; pieces made this frame: {}; recipe {} {}, first time seen: {}{spent})",
                        sm.look_frame, draw.ms, parts.iter().count(), draw.drawn, draw.spawned, draw.recipe, if draw.charging { "(charge turn)" } else { "" }, !draw.seen_recipe
                    );
                    let from = frame_from.expect("a frame before the look's");
                    if let Some(why) = outside {
                        sm.beside.push((false, sm.outside.len(), from, now));
                        sm.outside.push(format!("{line}; outside the kit: {why}"));
                    } else {
                        sm.beside.push((true, sm.slow.len(), from, now));
                        sm.slow.push(line);
                    }
                }
            }
            if let Some(l) = &director.player.look {
                if !sm.serials.contains(&l.serial) {
                    // The moves' stills are timed from the first look's first frame (the turn's text and waits before it are not the move).
                    if sm.serials.is_empty() {
                        (sm.since, sm.times_done) = (0., 0);
                    }
                    sm.serials.push(l.serial);
                    sm.stills = 0;
                    sm.charge_flags.push(l.charging);
                    // ML-6: every look asks for at least one of its move's own sounds.
                    sm.cues_total += director.player.look_cues as u32;
                    if director.player.look_cues == 0 && !move_looks::is_stat_look(&id) {
                        sm.failures.push(format!("{id}: a look asked for no sound cue"));
                    }
                }
                if l.move_id != id {
                    sm.failures.push(format!("{id}: the director played {}", l.move_id));
                }
                // A charge turn leaves the user on its spot.
                if l.charging && director.player.body != [Vec3::ZERO; 4] {
                    sm.failures.push(format!("{id}: the charge turn moved a Pokemon ({:?})", director.player.body));
                }
                sm.max_t = sm.max_t.max(l.t);
                // A stat change's look is the stripes over its Pokemon (the stage's own, no kit part): they count as what it drew.
                sm.parts_max = sm.parts_max.max(parts.iter().count() + usize::from(director.player.screen_fx.stripe.as_ref().is_some_and(|s| s.alpha > 0.)));
                if sm.pictures {
                    // Both models in frame: the pictures are all taken from the main view.
                    // `--battle-looks-own-view`: the stills keep the camera the director gives the look (the attacker's side), not the wide shot.
                    force_main = !std::env::args().any(|a| a == "--battle-looks-own-view");
                    // The moments are the ROW's (the look draws by t over the row's length, which a longer FireRed script does not change).
                    let u = (l.t / l.row_length.max(0.01)).clamp(0., 1.);
                    let hit = l.hit_secs / l.row_length.max(0.01);
                    let at = |m: f32| if m == 0. { hit } else if m < 0. { hit + 0.12 } else { m };
                    // One still a frame, in order: the engine takes one picture of a window per frame and skips the others, so a still that is due
                    // while another is asked for in the same frame waits for the next frame (none is lost).
                    if still_due(sm.since, &sm.times, sm.times_done) {
                        let name = format!("looks-{}-{}-{}-{}-{}.png", id.trim_start_matches("MOVE_").replace(':', "-").to_lowercase(), sm.foe.to_lowercase(), side, sm.serials.len(), sm.times_done + 1);
                        crate::flat_check::shoot(&mut c, path.with_file_name(&name));
                        // The move's own clock beside the still's time: a still that shows the move late says which of the two it is.
                        println!("[looks] {name}: {:.3} s since the first look began, the look's own clock {:.3} s", sm.since, l.t);
                        sm.shots.push(name);
                        sm.times_done += 1;
                    }
                    let plan: &[f32] = if !sm.times.is_empty() { &[] } else if scene.is_some() { &SCENE_STILLS } else if sm.late { &[-1.0] } else if sm.sheet { &[0.0, 0.7] } else if sm.when == "hit" { &[0.0] } else { &STILLS };
                    // `--battle-looks-when`: the one still is taken when the asked screen task shows (or, if it never does, near the end).
                    let fx = &director.player.screen_fx;
                    let shaking = fx.camera != [0.; 3] || fx.ground != [0.; 3] || director.player.mon_pose.iter().any(|p| p.offset.iter().any(|v| v.abs() > 0.05));
                    let fx_on = match sm.when.as_str() {
                        "tint" => fx.tint[3] > 0.25,
                        "shake" => shaking,
                        "backdrop" => fx.backdrop.is_some_and(|b| b.alpha > 0.25),
                        "wash" => fx.battler_tint.iter().any(|t| t[3] > 0.2),
                        _ => false,
                    };
                    if !sm.when.is_empty() && sm.when != "hit" && sm.stills == 0 && (fx_on || u >= 0.93) {
                        let name = format!("looks-{}-{}-{}-{}-1{}.png", id.trim_start_matches("MOVE_").replace(':', "-").to_lowercase(), sm.foe.to_lowercase(), side, sm.serials.len(), if fx_on { "" } else { "-notasked" });
                        crate::flat_check::shoot(&mut c, path.with_file_name(&name));
                        sm.shots.push(name);
                        sm.stills = 1;
                    }
                    // A sheet's stills come with the screen box of the two Pokemon, for the tool to crop to.
                    let pair = if sm.sheet { pair_box(&view, &characters, catalog.as_deref(), [side, side ^ 1]) } else { None };
                    while sm.when.is_empty() || sm.when == "hit" {
                        if !(sm.stills < plan.len() && u >= at(plan[sm.stills])) {
                            break;
                        }
                        let name = format!("looks-{}-{}-{}-{}-{}.png", id.trim_start_matches("MOVE_").replace(':', "-").to_lowercase(), sm.foe.to_lowercase(), side, sm.serials.len(), sm.stills + 1);
                        // Through flat_check's queue (one still a frame, in the order asked), the box written when the still is taken (a failed still leaves none).
                        let file = path.with_file_name(&name);
                        if let Some(b) = pair {
                            let boxed = path.with_file_name(format!("{name}.box"));
                            crate::flat_check::shoot_then(&mut c, file, move |_: On<ScreenshotCaptured>| {
                                let _ = std::fs::write(&boxed, format!("{:.4} {:.4} {:.4} {:.4}\n", b[0], b[1], b[2], b[3]));
                            });
                        } else {
                            crate::flat_check::shoot(&mut c, file);
                        }
                        sm.shots.push(name);
                        sm.stills += 1;
                    }
                }
                // The battle ends in the middle of a look (the director is given a new queue, as a return or a restart does).
                if kind == Kind::Cut && !sm.cut_done && l.t >= 0.3 * l.length {
                    sm.cut_done = true;
                    director.player.begin(vec![battle_director::Beat::Choose]);
                    return;
                }
            }
            if force_main {
                director.player.view = Some(battle_director::View::Main);
            }
            let expected = match kind {
                Kind::Plain | Kind::Cut => 1,
                Kind::NoEffect => 0,
                Kind::Multi => 3,
                Kind::TwoTurn => 2,
            };
            let over = if kind == Kind::NoEffect { sm.move_frames > 12 } else { sm.serials.len() >= expected || (kind == Kind::Cut && sm.cut_done) };
            if over && director.player.look.is_none() && director.player.choosing() {
                sm.settle += 1;
                if sm.settle < 4 {
                    return;
                }
                let name = format!("{id} ({kind:?})");
                if sm.max_t > move_looks::MAX_LOOK_SECS {
                    sm.failures.push(format!("{name}: its look ran {:.2} s", sm.max_t));
                }
                match kind {
                    Kind::NoEffect => {
                        if !sm.serials.is_empty() || sm.parts_max > 0 {
                            sm.failures.push(format!("{name}: a move with no effect showed a look"));
                        }
                    }
                    Kind::TwoTurn => {
                        if sm.charge_flags != [true, false] {
                            sm.failures.push(format!("{name}: the two turns were not a charge then the move ({:?})", sm.charge_flags));
                        }
                    }
                    _ => {
                        if sm.serials.len() != expected.min(if kind == Kind::Cut { 1 } else { expected }) {
                            sm.failures.push(format!("{name}: {} looks played, {expected} wanted", sm.serials.len()));
                        }
                    }
                }
                if kind != Kind::NoEffect {
                    if sm.parts_max == 0 {
                        sm.failures.push(format!("{name}: its look drew nothing"));
                    } else if kind == Kind::Plain {
                        sm.drawn += 1;
                    }
                }
                let left = parts.iter().count();
                if left > 0 {
                    sm.failures.push(format!("{name}: {left} parts left on the stage"));
                }
                if director.player.body != [Vec3::ZERO; 4] {
                    sm.failures.push(format!("{name}: a body offset is left ({:?})", director.player.body));
                }
                for (ch, tr, vis) in &characters {
                    if let Some(i) = ch.battle_side().filter(|_| ch.ready) {
                        sm.models_checked += 1;
                        let off = (tr.translation - battle_stage::Layout::of(&battle).battler(i)).length();
                        if off > 1e-3 {
                            sm.failures.push(format!("{name}: side {i} stands {off:.3} m off its spot after the look"));
                        }
                        // L4: every model is exactly at rest and in sight after every look, a cut one included.
                        if (tr.scale.x - sm.rest_scale[i]).abs() > 1e-3 || (tr.rotation.angle_between(battle_stage::facing(i))) > 1e-3 {
                            sm.failures.push(format!("{name}: side {i} is not at rest after the look (scale {:?}, rest {})", tr.scale, sm.rest_scale[i]));
                        }
                        if *vis == Visibility::Hidden {
                            sm.failures.push(format!("{name}: side {i} is left hidden after the look"));
                        }
                    }
                }
                if director.player.mon_pose != [firered_native_prototype::move_tasks::Pose::REST; 4] || director.player.screen_fx != battle_director::ScreenFx::default() || director.player.held_gone != [false; 4] {
                    sm.failures.push(format!("{name}: a pose, tint, shake or hold is left after the look"));
                }
                if tint.iter().any(|v| *v == Visibility::Visible) {
                    sm.failures.push(format!("{name}: the window's tint is left after the look"));
                }
                if kind == Kind::Plain {
                    sm.worst_ms.insert(id.clone(), sm.move_worst);
                }
                sm.sub += 1;
                sm.injected = false;
                sm.cut_done = false;
            } else if sm.move_frames > if scene.is_some() { 4 * STUCK_FRAMES } else { STUCK_FRAMES } {
                sm.failures.push(format!("{id} ({kind:?}): its look did not end (looks seen {}, parts {})", sm.serials.len(), sm.parts_max));
                sm.sub += 1;
                sm.injected = false;
                sm.cut_done = false;
                director.player.begin(vec![battle_director::Beat::Choose]);
            }
        }
    }
}

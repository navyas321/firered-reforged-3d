//! The work setup does: copy the game, import the player's own files, add shortcuts.
//! Runs on a worker thread; the window reads `Status` to show progress.

use crate::files::{Keys, Nsp, Rom};
use crate::payload::{self, Source};
use crate::system::{self, APP_NAME, GAME_EXE, ICON_FILE, SETUP_EXE};
use std::fs::File;
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

pub const CANCELLED: &str = "Cancelled.";
/// What a part says when its files were already added by this version of Setup: nothing was made.
pub const ALREADY_ADDED: &str = "Already added from these files. Nothing new to add.";
/// The FireRed import's scripts in the order they run (recipes.json names each group's).
pub const FIRERED_STAGES: [&str; 4] = ["import_battle_art.py", "import_music.py", "import_sound.py", "import_item_icons.py"];
/// What Let's Go's import makes, on the drive at once: the scenery and rooms (3,247 MiB) and the models (1,478 MiB) of a 1.3.3 install. An update
/// holds the same in the work folder, as a copy of what the game has. The 180: the arenas made since (about 5 MiB each).
const LETSGO_MADE: u64 = (3_247 + 1_478 + 180) << 20;
/// The moves made as their games made them (stage "move effects and sounds"): the files the made moves' own lists name of Let's Go's,
/// sounds, pictures and parts. Brilliant Diamond's (about 60 MiB) are inside the room its own sentence rounds up to.
const LETSGO_MOVES: u64 = 100 << 20;
/// Over the parts: what is made grows a little with a version, and Windows keeps writing beside Setup.
const LETSGO_SPARE: u64 = 1 << 30;

#[derive(Clone, Debug)]
pub struct LetsGo {
    pub game: Nsp,
    pub update: Option<Nsp>,
    pub keys: Keys,
}

/// Pokémon Brilliant Diamond (0.20.0, the importer switched on): the game, its update and the same keys file as Let's Go. Its import
/// (tools/letsgo/bdsp_import.py, which opens the files with the hactool Setup ships, bdsp_romfs.py) adds the models of the Pokémon beyond
/// the first 151 into the game's models folder beside Let's Go's.
#[derive(Clone, Debug)]
pub struct Bdsp {
    pub game: Nsp,
    pub update: Option<Nsp>,
    pub keys: Keys,
}

impl Bdsp {
    /// The three files as one import: the game is Brilliant Diamond's own game file, the update (when given) its update.
    pub fn checked(game: Nsp, update: Option<Nsp>, keys: Keys) -> Result<Self, String> {
        use crate::files::Game;
        if game.game != Game::BrilliantDiamond {
            return Err(format!("That file is {}, not Pokémon Brilliant Diamond.", game.game.name()));
        }
        if game.update {
            return Err("The Brilliant Diamond file you chose is an update. Choose the game itself in \"Game\" and the update in \"Update\".".into());
        }
        if let Some(u) = &update {
            if u.game != Game::BrilliantDiamond || !u.update {
                return Err("The Brilliant Diamond update file you chose is not Brilliant Diamond's update.".into());
            }
        }
        Ok(Self { game, update, keys })
    }
}

/// The sources whose whole import the player asked for once more: a file chosen in the window ("Choose a file only
/// to add it again"), or `--again` in a window-less run. A source not named here makes only the groups that are not
/// current for its files (notes::to_make, D-424): handing Setup the same files again makes nothing.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Again {
    pub firered: bool,
    pub letsgo: bool,
    pub bdsp: bool,
}

#[derive(Clone, Debug)]
pub struct Plan {
    pub dir: PathBuf,
    pub start_menu: bool,
    pub desktop: bool,
    /// `--no-shortcuts` (the automatic update): Setup does not touch the shortcuts at all, neither adding nor removing; the ones
    /// there stay as they are. An unticked box in the window is not this: `start_menu`/`desktop` false removes Setup's own shortcut.
    pub leave_shortcuts: bool,
    /// Write the Add/Remove Programs entry (under HKCU). A test or proof run still registers, but under its own key (`--register-as`), never the player's.
    pub register: bool,
    /// The key it is written to when `register` is true: `Registry::real()` for the player's run, `Registry::named` (`--register-as <name>`) for a test or proof run.
    pub registry: system::Registry,
    pub rom: Option<Rom>,
    pub letsgo: Option<LetsGo>,
    pub bdsp: Option<Bdsp>,
    pub again: Again,
    pub fullscreen: Option<bool>,
    pub source: Source,
    /// What an update could not add again from remembered files (choices::with_remembered): one plain line each, written to the setup log.
    pub not_added_again: Vec<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    Waiting,
    Running,
    Done,
    Failed,
}

#[derive(Clone, Debug)]
pub struct Part {
    pub title: String,
    pub state: State,
    /// Plain-language result shown under the part when it failed (or a note when it worked).
    pub message: String,
    /// When a helper program stopped the part: its last error line, one line with no folder names (`stop_cause`); setup-result.json
    /// carries it as the part's "cause" and the setup log as "STOPPED: ...". Empty when no helper stopped it.
    pub cause: String,
}

#[derive(Clone, Debug, Default)]
pub struct Status {
    pub parts: Vec<Part>,
    /// What is happening right now, in plain words.
    pub activity: String,
    /// 0..1 when the step can measure itself, None for "working…".
    pub fraction: Option<f32>,
    pub finished: bool,
    pub cancelled: bool,
    pub log_path: Option<PathBuf>,
    /// Counts every sign that a helper is still working: a new line it printed, processor time it used, bytes it
    /// wrote. The no-progress watch (`watch`) counts it as progress, so a long step that keeps working is never ended.
    pub pulse: u64,
    /// Counts only the new lines a helper printed. A helper that spins the processor or writes in a loop but prints
    /// nothing for ever moves `pulse` and not this; `watch`'s second, longer limit reads it.
    pub lines: u64,
    /// One of the player's files is being read: the window's button is Stop, which goes on without that file (`skip`).
    pub reading: bool,
    pub skip: bool,
    /// What an update could not add again from the remembered files, for the window's last page (`start_remembering`).
    pub not_added: Vec<String>,
}

pub type Shared = Arc<Mutex<Status>>;

/// How long every sign of work must stay still before the window says so (the player decides: nothing is stopped by itself in the window).
pub const QUIET_AFTER: Duration = Duration::from_secs(5 * 60);

/// Whether the job has shown no sign of work for `QUIET_AFTER`: the three signs a helper gives (a new line, processor time, bytes written: all in
/// `Status.pulse`) and what the window itself shows (the activity, the bar, the parts' states and messages). `look` is told the time since the work began
/// (a test hands in its own clock); it answers the whole minutes of quiet once they reach five, and None again with the next sign of work.
#[derive(Default)]
pub struct QuietWatch {
    seen: Option<(u64, u64, String, Option<u32>, Vec<(State, String)>)>,
    since: Duration,
}

/// The line under the bar once everything has been still for five minutes. What is true after Stop: the parts already finished are kept (each leaves its
/// note as it ends); the part that was running starts over, but for Let's Go's maps and rooms that were whole (goes_on.rs).
pub fn quiet_line(minutes: u64) -> String {
    format!("Nothing has happened for {minutes} minutes. You can stop and start again: the parts already finished are kept.")
}

impl QuietWatch {
    pub fn look(&mut self, s: &Status, now: Duration) -> Option<u64> {
        let signs = (s.pulse, s.lines, s.activity.clone(), s.fraction.map(f32::to_bits), s.parts.iter().map(|p| (p.state, p.message.clone())).collect::<Vec<_>>());
        if s.finished || self.seen.as_ref() != Some(&signs) {
            self.seen = Some(signs);
            self.since = now;
            return None;
        }
        let quiet = now.saturating_sub(self.since);
        (quiet >= QUIET_AFTER).then(|| quiet.as_secs() / 60)
    }
}

pub struct Job {
    pub status: Shared,
    pub cancel: Arc<AtomicBool>,
}

impl Plan {
    pub fn part_titles(&self) -> Vec<String> {
        let mut parts = vec!["Install the game".to_string()];
        if self.rom.is_some() {
            parts.push("Battle sprites, music and sounds from Pokémon FireRed".into());
        }
        if let Some(lg) = &self.letsgo {
            parts.push(format!("Models and scenery from {}", lg.game.game.name()));
        }
        if self.bdsp.is_some() {
            parts.push("Models of the Pokémon beyond the first 151 from Pokémon Brilliant Diamond".into());
        }
        parts.push("Shortcuts".into());
        parts
    }
}

/// The last run's trail (BL-2936): a few lines in the temp folder, written from the start, before
/// the install folder (and its setup-log.txt) exists. A run that stops without a word still says
/// how far it got.
pub fn trail_path() -> PathBuf {
    std::env::temp_dir().join("fr3d-setup-last.txt")
}

/// Starts the trail afresh, and makes any panic write its message and place into it (in a window-less
/// run nothing else would show it).
pub fn trail_start(what: &str) {
    let since = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
    let _ = std::fs::write(trail_path(), format!("{APP_NAME} Setup {} started ({what}), unix time {since}\n", env!("CARGO_PKG_VERSION")));
    let default = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        trail(&format!("stopped unexpectedly: {info}"));
        default(info);
    }));
}

/// Adds a line to the trail.
pub fn trail(text: &str) {
    if let Ok(mut f) = std::fs::OpenOptions::new().append(true).create(true).open(trail_path()) {
        let _ = writeln!(f, "{text}");
    }
}

/// Text of a panic payload.
fn panic_text(p: &(dyn std::any::Any + Send)) -> String {
    p.downcast_ref::<&str>().map(|s| s.to_string()).or_else(|| p.downcast_ref::<String>().cloned()).unwrap_or_default()
}

/// Starts the work on a background thread. `repaint` wakes the window.
pub fn start(plan: Plan, repaint: impl Fn() + Send + 'static) -> Job {
    start_job(plan, false, repaint)
}

/// The window's update: what was added before is added again from the remembered files (choices::add_remembered). Their reading is the job's, not the
/// window's: a file that does not answer is named, and Stop goes on without it.
pub fn start_remembering(plan: Plan, repaint: impl Fn() + Send + 'static) -> Job {
    start_job(plan, true, repaint)
}

fn waiting_parts(plan: &Plan) -> Vec<Part> {
    plan.part_titles().into_iter().map(|title| Part { title, state: State::Waiting, message: String::new(), cause: String::new() }).collect()
}

/// A player's file read as the job reads it: named in the trail and the window, ended by Stop, with no time limit.
struct Watching<'a, 'b>(&'a mut Ctx<'b>);

impl crate::choices::Reader for Watching<'_, '_> {
    fn read<T: Send + 'static>(&mut self, path: &Path, read: impl FnOnce(&Path, &std::sync::atomic::AtomicU64) -> Result<T, String> + Send + 'static) -> Option<T> {
        let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        self.0.mark(&format!("reading {name}, used before"));
        let file = path.to_path_buf();
        let watched = crate::watched::Watched::start(move |come| read(&file, come));
        follow(self.0, &name, watched, crate::watched::QUIET).ok()?.ok()
    }
}

fn start_job(mut plan: Plan, remember: bool, repaint: impl Fn() + Send + 'static) -> Job {
    let status = Arc::new(Mutex::new(Status { parts: waiting_parts(&plan), ..Default::default() }));
    let cancel = Arc::new(AtomicBool::new(false));
    let (st, stop) = (status.clone(), cancel.clone());
    std::thread::spawn(move || {
        // A panic here used to leave the job unfinished for ever: the window stuck on its step, and a
        // window-less run waiting at no CPU with nothing in any log (BL-2936). Now the running part
        // fails with a plain message, the rest are skipped, and the job finishes.
        let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            if remember {
                let mut cx = Ctx { st: &st, cancel: &stop, repaint: &repaint, log: None, began: std::time::Instant::now(), stop: None, stopped: Vec::new() };
                cx.activity("Looking for the files used before", None);
                let missing = crate::choices::add_remembered(&mut plan, &mut Watching(&mut cx));
                let mut s = st.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
                (s.parts, s.not_added) = (waiting_parts(&plan), missing);
            }
            run(&plan, &st, &stop, &repaint)
        }));
        let mut s = st.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        if let Err(panic) = outcome {
            let detail = panic_text(&*panic);
            let message = UNEXPECTED_STOP.to_string();
            let mut stopped = false;
            for p in s.parts.iter_mut() {
                match p.state {
                    State::Running | State::Waiting if !stopped => {
                        p.state = State::Failed;
                        p.message = message.clone();
                        stopped = true;
                    }
                    State::Running | State::Waiting => {
                        p.state = State::Failed;
                        p.message = "Skipped because Setup stopped unexpectedly.".into();
                    }
                    _ => {}
                }
            }
            if let Some(log) = s.log_path.clone() {
                if let Ok(mut f) = std::fs::OpenOptions::new().append(true).open(log) {
                    let _ = writeln!(f, "FAILED: Setup stopped unexpectedly: {detail}");
                }
            }
        }
        s.finished = true;
        s.cancelled = stop.load(Ordering::Relaxed);
        s.fraction = None;
        drop(s);
        repaint();
    });
    Job { status, cancel }
}

struct Ctx<'a> {
    st: &'a Shared,
    cancel: &'a AtomicBool,
    repaint: &'a (dyn Fn() + Send),
    log: Option<File>,
    /// When the work began: the log's time marks count from here.
    began: std::time::Instant,
    /// What the last helper program that ended with a failure printed last (`Stop`); `finish_part` reads it into the failed part.
    stop: Option<Stop>,
    /// The maps (and rooms) the last helper program ended without making whole, as (name, step): it finished with exit code 3 and named each in a "STOPPED MAP" line
    /// (stop-named-not-fatal). Setup goes on with the others made; `stopped_groups` puts these into the import notes.
    stopped: Vec<(String, String)>,
}

impl Ctx<'_> {
    /// A line in the log that says how far into the run a step began or ended ("[ 312 s] unpacked"): what took
    /// the time in a long import can be read from the log (0.10.1's 16-minute update could not be).
    fn mark(&mut self, what: &str) {
        let line = format!("[{:>4} s] {what}", self.began.elapsed().as_secs());
        self.log(&line);
    }
    fn activity(&self, text: &str, fraction: Option<f32>) {
        let mut s = self.st.lock().unwrap();
        s.activity = text.into();
        s.fraction = fraction;
        drop(s);
        (self.repaint)();
    }
    /// A sign that a helper is working; `printed` is how many new lines of output it printed since the last sign (each is
    /// counted, however many came between two looks).
    fn pulse(&self, printed: u64) {
        let mut s = self.st.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        s.pulse = s.pulse.wrapping_add(1);
        s.lines = s.lines.wrapping_add(printed);
    }
    fn fraction(&self, f: f32) {
        self.st.lock().unwrap().fraction = Some(f.clamp(0., 1.));
        (self.repaint)();
    }
    fn part(&self, index: usize, state: State, message: &str) {
        let mut s = self.st.lock().unwrap();
        if let Some(p) = s.parts.get_mut(index) {
            p.state = state;
            p.message = message.into();
        }
        drop(s);
        (self.repaint)();
    }
    /// A part that a helper program stopped: the plain message for the player, and the helper's own last error line as `cause`.
    fn part_stopped(&self, index: usize, message: &str, cause: &str) {
        let mut s = self.st.lock().unwrap();
        if let Some(p) = s.parts.get_mut(index) {
            p.state = State::Failed;
            p.message = message.into();
            p.cause = cause.into();
        }
        drop(s);
        (self.repaint)();
    }
    fn log(&mut self, text: &str) {
        if let Some(f) = self.log.as_mut() {
            let _ = writeln!(f, "{text}");
        }
        trail(text);
    }
    fn cancelled(&self) -> bool {
        self.cancel.load(Ordering::Relaxed)
    }
}

/// BL-3107: the marker the game reads at start while setup works in its folder (system::UPDATING). Made when the
/// work begins; removed when it ends, by any way out of `run`: done, failed, cancelled or a panic (dropped while
/// unwinding). A setup that is killed leaves it, and the game ignores it after an hour.
struct Updating(PathBuf);

impl Updating {
    fn begin(dir: &Path) -> Option<Self> {
        std::fs::create_dir_all(dir).ok()?;
        let path = dir.join(system::UPDATING);
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
        std::fs::write(&path, now.to_string()).ok()?;
        Some(Self(path))
    }
}

/// How many times, and how far apart, the marker's removal is tried: a scanner or a backup program may hold the file for a moment, and a marker left behind
/// keeps the game saying it is being updated for an hour.
const MARKER_TRIES: u32 = 25;
const MARKER_GAP: Duration = Duration::from_millis(200);

impl Drop for Updating {
    fn drop(&mut self) {
        for attempt in 1..=MARKER_TRIES {
            match std::fs::remove_file(&self.0) {
                Err(e) if e.kind() != std::io::ErrorKind::NotFound => {
                    if attempt == MARKER_TRIES {
                        trail(&format!("the updating marker could not be removed ({e}); the game takes it as gone after an hour: {}", self.0.display()));
                    } else {
                        std::thread::sleep(MARKER_GAP);
                    }
                }
                _ => break,
            }
        }
    }
}

/// Waits for a read of one of the player's files, saying in the window how it goes. No time limit: it ends when the read does, when the player stops
/// it (Setup goes on without that file) or when the whole run is cancelled.
fn follow<T: Send + 'static>(cx: &mut Ctx, name: &str, mut read: crate::watched::Watched<T>, quiet: Duration) -> Result<T, String> {
    {
        let mut s = cx.st.lock().unwrap();
        (s.reading, s.skip) = (true, false);
    }
    let out = loop {
        match read.done(Duration::from_millis(100)) {
            Ok(Some(value)) => break Ok(value),
            Err(()) => break Err(format!("The read of {name} broke off. Run Setup again.")),
            Ok(None) => {}
        }
        if cx.st.lock().unwrap().skip {
            break Err(format!("Setup went on without {name}: you stopped the reading of it. Choose it again, or run Setup again when it can be read."));
        }
        if cx.cancelled() {
            break Err(CANCELLED.into());
        }
        let line = read.line(name, quiet);
        cx.activity(&line, None);
    };
    let mut s = cx.st.lock().unwrap();
    (s.reading, s.skip) = (false, false);
    drop(s);
    out
}

/// The notes' records of the player's files a part reads (name, size, fingerprint), each named in the log before it is read. A file that cannot be read
/// is left out, as before; one the player stops the reading of ends the part with a message.
fn sources_of(cx: &mut Ctx, what: &str, paths: &[PathBuf]) -> Result<Vec<crate::notes::Source>, String> {
    let mut sources = Vec::new();
    for path in paths {
        let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        cx.mark(&format!("{what}: reading {name} to see whether it changed"));
        let file = path.clone();
        let read = crate::watched::Watched::start(move |come| crate::notes::fingerprint_counted(&file, come));
        match follow(cx, &name, read, crate::watched::QUIET) {
            Ok(Ok(source)) => sources.push(source),
            Ok(Err(_)) => {}
            Err(e) => {
                cx.log(&format!("{what}: {e}"));
                return Err(e);
            }
        }
    }
    Ok(sources)
}

fn run(plan: &Plan, st: &Shared, cancel: &AtomicBool, repaint: &(dyn Fn() + Send)) {
    let mut cx = Ctx { st, cancel, repaint, log: None, began: std::time::Instant::now(), stop: None, stopped: Vec::new() };
    let mut index = 0;
    trail(&format!("install folder {}", plan.dir.display()));
    // Fresh: missing or empty (a folder just made with the Browse dialog's "New folder" counts). Decided before
    // the marker is made in it.
    let fresh_folder = std::fs::read_dir(&plan.dir).map_or(true, |mut d| d.next().is_none());
    let _updating = Updating::begin(&plan.dir);
    if _updating.is_none() {
        trail("the updating marker could not be written");
    }
    #[cfg(test)]
    if plan.dir.ends_with("panic-test") {
        panic!("test panic");
    }

    cx.part(index, State::Running, "");
    let game = install_game(plan, &mut cx, !fresh_folder);
    let game_ok = finish_part(&mut cx, index, game, "The game is installed.");
    index += 1;
    if !game_ok {
        for i in index..cx.st.lock().unwrap().parts.len() {
            cx.part(i, State::Failed, "Skipped because the game could not be installed.");
        }
        // A fresh folder holding a half-copied game is emptied again (an existing install is
        // never left half-copied: its copy step can't be cancelled, see install_game).
        if fresh_folder {
            cx.log = None;
            let _ = std::fs::remove_dir_all(&plan.dir);
            let _ = std::fs::create_dir_all(&plan.dir).and_then(|_| std::fs::remove_dir(&plan.dir));
        }
        return;
    }

    let work = work_dir(plan);
    // The work folder goes however this run ends: done, a failed part, a cancel, or a panic.
    let _work_guard = WorkGuard(work.clone(), work_note());
    // D-424: what each source has to make for the files it is handed. A group made by the current recipe from these
    // same files is left alone, so an import handed the files it already used makes nothing, and one raised recipe
    // makes its own group, not the whole source again. (BL-2928: a note says what an import made and from which
    // file: name, size, fingerprint; never the file. The keys file is never fingerprinted or named.)
    let rom_paths: Vec<_> = plan.rom.iter().map(|rom| rom.path.clone()).collect();
    let rom_read = sources_of(&mut cx, "FireRed", &rom_paths);
    let rom_sources = rom_read.clone().unwrap_or_default();
    let rom_groups = plan.rom.as_ref().filter(|_| rom_read.is_ok()).map(|_| crate::notes::to_make(&plan.dir, "FireRed", &rom_sources, plan.again.firered)).unwrap_or_default();
    let lg_paths: Vec<_> = plan
        .letsgo
        .iter()
        .flat_map(|lg| std::iter::once(&lg.game.path).chain(lg.update.as_ref().map(|u| &u.path)))
        .cloned()
        .collect();
    let lg_read = sources_of(&mut cx, "Let's Go", &lg_paths);
    let lg_sources = lg_read.clone().unwrap_or_default();
    let mut lg_groups = plan.letsgo.as_ref().filter(|_| lg_read.is_ok()).map(|_| crate::notes::to_make(&plan.dir, "Let's Go", &lg_sources, plan.again.letsgo)).unwrap_or_default();
    // Brilliant Diamond: its models sit in the models folder Let's Go's Pokémon replace, and the Let's Go import carries the ones the game has over
    // either way (keep_bdsp_models, #823), so they are not made again because Let's Go's are (review of D-1291, proposal 8). Their size is Let's Go's
    // rule on their own height (bdsp_import make_variant, drawn_height) and their stride is Let's Go's measure (stride_speed): when Let's Go's Pokémon
    // were made and Brilliant Diamond's were not, those two numbers are written again from the models already made (refresh_bdsp_numbers: no game file,
    // no model made).
    let bd_paths: Vec<_> = plan
        .bdsp
        .iter()
        .flat_map(|bd| std::iter::once(&bd.game.path).chain(bd.update.as_ref().map(|u| &u.path)))
        .cloned()
        .collect();
    let bd_read = sources_of(&mut cx, "Brilliant Diamond", &bd_paths);
    let bd_sources = bd_read.clone().unwrap_or_default();
    let world_bd = plan.bdsp.as_ref().filter(|_| bd_read.is_ok());
    if plan.letsgo.is_some() && lg_read.is_ok() {
        lg_groups = with_undressed_world_of(&crate::notes::recipes(), &plan.dir, lg_groups, world_bd.is_some());
    }
    let lg_pokemon = lg_groups.iter().any(|g| g.group == "letsgo_pokemon");
    let mut bd_remade = false;
    let mut bd_row_refreshed = false;
    let bd_groups = plan.bdsp.as_ref().filter(|_| bd_read.is_ok()).map(|_| crate::notes::to_make(&plan.dir, "Brilliant Diamond", &bd_sources, plan.again.bdsp)).unwrap_or_default();
    // Brilliant Diamond's reading beside the Let's Go importer: only when both are made in this run and Brilliant Diamond makes models (a row that
    // only writes numbers, or none, opens no game file).
    let bd_beside_wanted = plan.letsgo.is_some()
        && !lg_groups.is_empty()
        && plan.bdsp.is_some()
        && !bd_groups.is_empty()
        && bd_step(bd_groups.first().and_then(|g| g.areas.clone()), false).import
        && !moves_only(bd_step(bd_groups.first().and_then(|g| g.areas.clone()), false).kinds.as_deref());
    let mut bd_beside_run = BdBeside::Off;
    let names = |groups: &[crate::notes::Recipe]| groups.iter().map(|g| g.group.as_str()).collect::<Vec<_>>().join(", ");
    let needs_tools = !rom_groups.is_empty() || !lg_groups.is_empty() || !bd_groups.is_empty();
    let tools = if needs_tools { prepare_tools(plan, &work, &mut cx) } else { Ok(()) };

    if let Some(rom) = &plan.rom {
        cx.part(index, State::Running, "");
        let nothing = rom_groups.is_empty();
        cx.mark(&if nothing { "FireRed: already made from this file by this version; nothing to make".to_string() } else { format!("FireRed: making {}", names(&rom_groups)) });
        let result = if nothing { rom_read.clone().map(|_| ()) } else { tools.clone().and_then(|_| import_firered(rom, &plan.dir, &work, &mut cx, &rom_groups)) };
        if result.is_ok() {
            let made: Vec<_> = rom_groups.iter().map(|g| crate::notes::note(&g.group, rom_sources.clone(), "")).collect();
            if let Err(e) = crate::notes::write(&plan.dir, &made) {
                cx.log(&format!("import note not written: {e}"));
            }
            // D-58: where the file was, so an update can add from it again by itself.
            if let Err(e) = crate::choices::remember_firered(&plan.dir, &rom.path) {
                cx.log(&format!("file location not remembered: {e}"));
            }
        }
        cx.mark("FireRed: ended");
        finish_part(&mut cx, index, result, if nothing { ALREADY_ADDED } else { "Battle sprites, music and sounds are ready." });
        index += 1;
    }
    if let Some(lg) = &plan.letsgo {
        cx.part(index, State::Running, "");
        if bd_beside_wanted && tools.is_ok() {
            if let Some(bd) = &plan.bdsp {
                let kinds = bd_step(bd_groups.first().and_then(|g| g.areas.clone()), false).kinds;
                bd_begin_made(&plan.dir, &format!("{bd_sources:?}"));
                bd_beside_run = bd_beside(bd, &plan.dir, &work, kinds.as_deref());
            }
        }
        let nothing = lg_groups.is_empty();
        cx.mark(&if nothing { "Let's Go: already made from these files by this version; nothing to make".to_string() } else { format!("Let's Go: making {}", names(&lg_groups)) });
        let result = if nothing {
            lg_read.clone().map(|_| String::new())
        } else {
            models_clock(&mut cx, "Let's Go", |cx| tools.clone().and_then(|_| import_letsgo(lg, &plan.dir, &work, cx, &lg_groups, &mut bd_beside_run, world_bd)))
        };
        if let Ok(added) = &result {
            let old = crate::notes::read(&plan.dir);
            let made: Vec<_> = lg_groups
                .iter()
                .map(|g| {
                    let n = crate::notes::note(&g.group, lg_sources.clone(), if g.group == "letsgo_pokemon" { added.trim_end_matches('.') } else { "" });
                    crate::notes::with_stopped(n, &old, g.areas.as_deref(), stopped_of(&g.group, &cx.stopped))
                })
                .collect();
            if let Err(e) = crate::notes::write(&plan.dir, &made) {
                cx.log(&format!("import note not written: {e}"));
            }
            if let Err(e) = crate::choices::remember_letsgo(&plan.dir, lg) {
                cx.log(&format!("file locations not remembered: {e}"));
            }
        }
        cx.mark("Let's Go: ended");
        let ok = match &result {
            _ if nothing => ALREADY_ADDED.to_string(),
            Ok(added) if !added.is_empty() => format!("Let's Go models, scenery and battle arenas are ready. {added}"),
            _ => "Let's Go models, scenery and battle arenas are ready.".to_string(),
        };
        let ok = if world_bd.is_none() && lg_groups.iter().any(|g| g.group == "letsgo_world") {
            format!("{ok} The places added to the world keep Let's Go's look, as no Brilliant Diamond files were given.")
        } else {
            ok
        };
        let ok = if cx.stopped.is_empty() || result.is_err() {
            ok
        } else {
            format!("{ok} {} area(s) could not be finished; the next update makes them again (the log names them).", cx.stopped.len())
        };
        finish_part(&mut cx, index, result.map(|_| ()), &ok);
        index += 1;
    }
    if let Some(bd) = &plan.bdsp {
        let bd_began = std::time::Instant::now();
        cx.part(index, State::Running, "");
        // Rows the install lacks that change nothing it holds (areas "none") are only noted: the group is made for no kind at all.
        let step = bd_step(bd_groups.first().and_then(|g| g.areas.clone()), bd_groups.is_empty());
        let (kinds, nothing, row_refresh) = (step.kinds, !step.import, step.refresh);
        cx.mark(&if bd_groups.is_empty() {
            "Brilliant Diamond: already made from these files by this version; nothing to make".to_string()
        } else if nothing && row_refresh {
            format!("Brilliant Diamond: {} is written on the models already made; no game file opened, no model made again", names(&bd_groups))
        } else if nothing {
            format!("Brilliant Diamond: {} changes nothing already made; noted, no model made again", names(&bd_groups))
        } else if moves_only(kinds.as_deref()) {
            format!("Brilliant Diamond: making {}: its moves alone, no Pokemon made again", names(&bd_groups))
        } else if let Some(k) = &kinds {
            format!("Brilliant Diamond: making {} for the kinds {}", names(&bd_groups), k.join(", "))
        } else {
            format!("Brilliant Diamond: making {}", names(&bd_groups))
        });
        bd_remade = !nothing && !moves_only(kinds.as_deref());
        if bd_remade {
            crate::goes_on::bd_begin(&plan.dir, &format!("{bd_sources:?}"));
            if bd_made_dir(&plan.dir).is_dir() {
                bd_begin_made(&plan.dir, &format!("{bd_sources:?}"));
            }
        }
        // What ran beside has said its own start and end.
        let alone = !nothing && matches!(bd_beside_run, BdBeside::Off | BdBeside::Waiting { .. });
        let began = alone.then(|| models_began(&mut cx, "Brilliant Diamond"));
        let result = if nothing { bd_read.clone().map(|_| ()) } else { tools.clone().and_then(|_| import_bdsp(bd, &plan.dir, &work, &mut cx, kinds.as_deref(), &mut bd_beside_run)) };
        if let Some(began) = began {
            models_ended(&mut cx, "Brilliant Diamond", began);
        }
        // A row written on the models already made (their numbers measured again): no game file is opened, no model is made again.
        let result = result.and_then(|_| if row_refresh { tools.clone().and_then(|_| refresh_bdsp_numbers(&plan.dir, &work, &mut cx)) } else { Ok(()) });
        bd_row_refreshed = row_refresh && result.is_ok();
        if result.is_ok() {
            // (A run for the moves alone leaves a stopped models run's records where they are.)
            if !moves_only(kinds.as_deref()) {
                crate::goes_on::bd_end(&plan.dir);
            }
            let made: Vec<_> = bd_groups.iter().map(|g| crate::notes::note(&g.group, bd_sources.clone(), "")).collect();
            if let Err(e) = crate::notes::write(&plan.dir, &made) {
                cx.log(&format!("import note not written: {e}"));
            }
        }
        // BUG-6d8abaac: an update can add these models again by itself only from files Setup remembers.
        if result.is_ok() {
            if let Err(e) = crate::choices::remember_bdsp(&plan.dir, bd) {
                cx.log(&format!("file locations not remembered: {e}"));
            }
        }
        cx.mark(&format!("Brilliant Diamond: ended, {:.1} min", bd_began.elapsed().as_secs_f64() / 60.0));
        finish_part(&mut cx, index, result, if nothing { ALREADY_ADDED } else { "The Pokémon beyond the first 151 are ready." });
        index += 1;
    }
    if !bd_row_refreshed && bd_numbers_need_refresh(lg_pokemon, bd_remade, &plan.dir) {
        // Not a failure of the install when it cannot: the models keep the numbers they have.
        cx.mark("Brilliant Diamond: sizes and strides written again from the models already made");
        if let Err(e) = tools.clone().and_then(|_| refresh_bdsp_numbers(&plan.dir, &work, &mut cx)) {
            cx.log(&format!("Brilliant Diamond sizes not refreshed: {e}"));
        }
    }
    let ended_well = !cancel.load(Ordering::Relaxed) && cx.st.lock().unwrap().parts.iter().all(|p| !matches!(p.state, State::Failed));
    drop_bd_leftovers(&plan.dir, bd_remade, ended_well);
    if needs_tools {
        cx.activity("Cleaning up", None);
        clear_work(&work);
    }
    if !work.exists() {
        let _ = std::fs::remove_file(work_note());
    }

    cx.part(index, State::Running, "");
    // Once the game is installed it is always registered (shortcuts, Add/Remove Programs), even
    // when an import failed or was cancelled, so it never sits on disk unremovable.
    let result = finish_install(plan, &mut cx);
    finish_part(&mut cx, index, result, "");
    cx.activity("", None);
}

fn finish_part(cx: &mut Ctx, index: usize, result: Result<(), String>, ok: &str) -> bool {
    match result {
        Ok(()) => {
            cx.part(index, State::Done, ok);
            true
        }
        Err(e) => {
            cx.log(&format!("FAILED: {e}"));
            // A helper that stopped says why in its last line: the part carries it (setup-result.json "cause"). It is read once, here.
            let cause = cx.stop.take().and_then(|s| s.cause).unwrap_or_default();
            cx.part_stopped(index, &e, &cause);
            false
        }
    }
}

/// The room the work folder is chosen by: the larger of the two imports' peaks, and Let's Go's with Brilliant Diamond's models made beside it.
fn work_need(letsgo: Option<u64>, bdsp: Option<u64>) -> u64 {
    let both = if bdsp.is_some() { BDSP_READ_IN_PLACE } else { 0 };
    letsgo.map_or(1 << 30, |lg| lg + both).max(bdsp.unwrap_or(0))
}

/// Hands the stopped run's work to this one.
fn take_up(dir: &Path, stamp: &str, assets: &Path, went_on: bool, copy_installed: &mut dyn FnMut() -> Result<(), String>) -> Result<bool, String> {
    let took = crate::goes_on::take(dir, stamp, assets);
    if went_on && !assets.join("letsgo").is_dir() {
        copy_installed()?;
    }
    Ok(took)
}

/// A stopped Brilliant Diamond import leaves its records in the game for the next one. A run that ends well without making its models takes them out.
fn drop_bd_leftovers(dir: &Path, bd_made: bool, ended_well: bool) {
    if ended_well && !bd_made {
        crate::goes_on::bd_end(dir);
    }
}

/// The work folder's removal at the end of a run. A part that failed or was cancelled leaves what its importers made whole, so that goes into the
/// install first (D-1426); after a run that ended well `goes_on::end` has taken the marker away and nothing is kept.
fn clear_work(work: &Path) {
    crate::goes_on::keep(work);
    let _ = std::fs::remove_dir_all(work);
}

/// Large temporary files go where there is room: the temp folder, else next to the install.
fn work_dir(plan: &Plan) -> PathBuf {
    let temp = std::env::temp_dir().join(format!("{APP_NAME} setup"));
    let need = work_need(plan.letsgo.as_ref().map(letsgo_space), plan.bdsp.as_ref().map(bdsp_space));
    if system::free_space(&temp).is_some_and(|free| free >= need) {
        temp
    } else {
        // Noted in the temp folder (a few bytes) so the next start can remove it even if this
        // run dies before the install is registered.
        let work = plan.dir.join(".setup-work");
        let _ = std::fs::write(work_note(), work.to_string_lossy().as_bytes());
        work
    }
}

/// Removes the work folder, and the note (the second path) naming it, when dropped, which also happens while a panic
/// unwinds. A helper that was just ended may hold a file of the folder for a moment (Windows closes its handles as the
/// process goes), so the removal is tried again for about two seconds before it is left to the next start's sweep.
struct WorkGuard(PathBuf, PathBuf);

impl Drop for WorkGuard {
    fn drop(&mut self) {
        crate::goes_on::keep(&self.0);      // a stopped run's maps and rooms, for the next one (D-1426)
        for attempt in 0..10 {
            if std::fs::remove_dir_all(&self.0).is_ok() || !self.0.exists() {
                break;
            }
            if attempt < 9 {
                std::thread::sleep(Duration::from_millis(200));
            }
        }
        if !self.0.exists() {
            let _ = std::fs::remove_file(&self.1);
        }
    }
}

/// Where a work folder placed next to the install is noted while it exists.
fn work_note() -> PathBuf {
    std::env::temp_dir().join("fr3d-setup-work.txt")
}

/// What hactool writes of the whole game when the update is applied: 5.06 GB measured (18,022 files); the copies of the program files are still on the disk then.
const BDSP_UNPACKED: u64 = 5 << 30;

/// Room Brilliant Diamond's stage needs at its peak: the copies of the two program files (7.35 GB), the unpacked game beside them (5.06 GB) and the
/// models it makes (about 0.4 GB, with room to spare).
pub fn bdsp_space(bd: &Bdsp) -> u64 {
    bd.game.program.size + bd.update.as_ref().map_or(0, |u| u.program.size) + BDSP_UNPACKED + (1 << 30)
}

/// Brilliant Diamond's import: bdsp_import.py opens the player's files with Setup's hactool into the work folder (bdsp_romfs.py, which
/// takes the title keys from the files' own tickets) and writes the models of kinds 152 to 386 into the game's models folder, its
/// manifest merged with Let's Go's (bdsp_stages.merge_manifest). A kind that cannot be read is listed and fails the step, named.
/// Whether Brilliant Diamond's drawn sizes and strides are to be written again: Let's Go's Pokémon were made in this run (their size rule and stride
/// measure are the ones Brilliant Diamond's models use), Brilliant Diamond's own were not (made, they have the new numbers), and the game holds
/// models Brilliant Diamond made.
fn bd_numbers_need_refresh(lg_pokemon_made: bool, bd_made: bool, dir: &Path) -> bool {
    lg_pokemon_made
        && !bd_made
        && std::fs::read_to_string(dir.join("assets/models/slice-models.json"))
            .ok()
            .and_then(|t| serde_json::from_str::<Vec<serde_json::Value>>(&t).ok())
            .is_some_and(|list| list.iter().any(|e| e["source"] == "bdsp" && e["bd_key"].is_string()))
}

/// What Setup does for Brilliant Diamond given the areas `to_make` found: the kinds to make again (None: the whole group), whether the importer runs at
/// all, and whether the models already made are measured again (a row that names `numbers`: no game file opened).
pub struct BdStep {
    pub kinds: Option<Vec<String>>,
    pub import: bool,
    pub refresh: bool,
}

fn bd_step(areas: Option<Vec<String>>, no_group: bool) -> BdStep {
    let refresh = areas.as_ref().is_some_and(|a| a.iter().any(|x| x == crate::notes::REFRESH_AREAS));
    let mut kinds = areas.map(|a| a.into_iter().filter(|x| x != crate::notes::REFRESH_AREAS).collect::<Vec<_>>());
    // "moves" stands in the list only when nothing else is to be made: a run for kinds makes the moves too.
    if let Some(k) = kinds.as_mut().filter(|k| k.len() > 1) {
        k.retain(|x| x != crate::notes::MOVES_AREAS);
    }
    let import = !no_group && !kinds.as_ref().is_some_and(|k| k.is_empty());
    BdStep { kinds, import, refresh }
}

/// Whether the kinds `bd_step` gives say the moves alone.
fn moves_only(kinds: Option<&[String]>) -> bool {
    kinds.is_some_and(|k| k.len() == 1 && k[0] == crate::notes::MOVES_AREAS)
}

/// `bdsp_import.py --refresh-numbers`: the drawn size and the stride of each Brilliant Diamond model measured again on its own file, with Let's Go's
/// rule as it is now. Opens no game file; needs only the tools Let's Go's import has prepared.
fn refresh_bdsp_numbers(dir: &Path, work: &Path, cx: &mut Ctx) -> Result<(), String> {
    let mut cmd = python_cmd(work, "tools/letsgo/bdsp_import.py");
    cmd.arg("--refresh-numbers").arg(dir.join("assets"));
    run_tool_with(&mut cmd, cx, false, |_, _| {}).map(|_| ())
}

/// Room the first way needs: what the kinds read of the game (under 0.8 GB, written once) and the models they make (about 0.4 GB), with room to spare.
const BDSP_READ_IN_PLACE: u64 = 2 << 30;

/// The disk-space refusals: the small one of the first way, and the stage's own message (as it always was) on the way back.
fn bdsp_space_message(unpack: bool, need: u64) -> String {
    let gb = need.div_ceil(1 << 30);
    if unpack {
        format!("There isn't enough free disk space. Unpacking Brilliant Diamond needs about {gb} GB while it unpacks; free up some space and try again.")
    } else {
        format!("There isn't enough free disk space. Brilliant Diamond needs about {gb} GB while its Pokémon are made; free up some space and try again.")
    }
}

/// What runs a helper command of the Brilliant Diamond stage: the real one is `run_tool_with`; a test hands in its own.
type BdRunner<'a> = dyn FnMut(&mut Ctx, &mut std::process::Command) -> Result<Vec<String>, String> + 'a;

/// The arguments that name Brilliant Diamond's files and the work folder, for the reading and for the unpack alike. The keys go by path only.
fn bd_sources(cmd: &mut std::process::Command, bd: &Bdsp, bdwork: &Path) {
    let path_arg = |cmd: &mut std::process::Command, name: &str, path: &Path| {
        let mut a = std::ffi::OsString::from(format!("--{name}="));
        a.push(path);
        cmd.arg(a);
    };
    path_arg(cmd, "nsp", &bd.game.path);
    if let Some(u) = &bd.update {
        path_arg(cmd, "update-nsp", &u.path);
    }
    path_arg(cmd, "keys", &bd.keys.path);
    path_arg(cmd, "work", bdwork);
}

/// The reading to start beside the Let's Go importer: the same command the part itself would run first, the work folder made.
fn bd_beside(bd: &Bdsp, dir: &Path, work: &Path, kinds: Option<&[String]>) -> BdBeside {
    let bdwork = work.join("bdsp");
    if std::fs::create_dir_all(&bdwork).is_err() || std::fs::write(letsgo_runs_file(work), "").is_err() {
        return BdBeside::Off;
    }
    let mut read = python_cmd(work, "tools/letsgo/bdsp_import.py");
    read.arg("--read-in-place");
    bd_sources(&mut read, bd, &bdwork);
    let made = bd_made_dir(dir);
    // The list of an earlier run's is not trusted: this run's is written from its own models and the records of the ones that stand.
    let _ = std::fs::remove_file(bd_made_list(dir));
    let mut build = bd_build_cmd(work, kinds, &made);
    build.env("FR3D_IMPORT_CLAIMS", claims_dir(work)).env("FR3D_IMPORT_BESIDE", letsgo_runs_file(work));
    BdBeside::Waiting { read, build, room: BDSP_READ_IN_PLACE, work: work.to_path_buf() }
}

/// `kinds`: the national numbers to make again (a row that names kinds); the other models and the balls are left as the game has them.
fn import_bdsp(bd: &Bdsp, dir: &Path, work: &Path, cx: &mut Ctx, kinds: Option<&[String]>, beside: &mut BdBeside) -> Result<(), String> {
    let free = system::free_space(work);
    let mut run = |cx: &mut Ctx, cmd: &mut std::process::Command| {
        run_tool_with(cmd, cx, true, |cx, seen: &str| {
            if let Some((text, fraction)) = bdsp_bar(seen) {
                cx.activity(&text, Some(fraction));
            }
        })
    };
    import_bdsp_with(bd, dir, work, cx, kinds, free, &mut run, Some(beside))
}

/// The stage. First way: the importer's `--read-in-place` step opens the two game files where they are and writes only the files the kinds read
/// (under 0.8 GB) into the work folder, then the importer runs on that folder: no copy of the program files, no unpack. Way back: when that step
/// fails for any reason, one plain line goes to the log and the stage goes on as it always did (the importer copies and unpacks the game with
/// hactool); only then is the large share of free disk asked for. The keys are given by path to the importer, never logged or written.
fn import_bdsp_with(bd: &Bdsp, dir: &Path, work: &Path, cx: &mut Ctx, kinds: Option<&[String]>, free: Option<u64>, run: &mut BdRunner, beside: Option<&mut BdBeside>) -> Result<(), String> {
    let bdwork = work.join("bdsp");
    let moves_alone = moves_only(kinds);
    let sources = |cmd: &mut std::process::Command| {
        bd_sources(cmd, bd, &bdwork);
        if moves_alone {
            cmd.arg("--moves");
        }
    };
    std::fs::create_dir_all(&bdwork).map_err(|e| e.to_string())?;
    // Made beside the Let's Go importer (BdBeside): its end is taken up here.
    cx.activity("Reading Brilliant Diamond's game files", Some(0.0));
    let beside_end = match beside {
        Some(b) => b.finish(cx),
        None => None,
    };
    if let Some((true, made)) = beside_end {
        let _ = std::fs::remove_dir_all(&bdwork);
        if made.as_ref().is_err_and(|e| e == CANCELLED) {
            return Err(CANCELLED.into());
        }
        // What was made goes in, also when a kind failed; the failed run's own cause is kept for the part.
        let stop = cx.stop.take();
        cx.activity("Adding Brilliant Diamond's Pokémon to the game", None);
        let taken = bd_take_made(dir, work, cx, run, made.is_err());
        if made.is_err() {
            cx.stop = stop;
        }
        return match taken.and(made) {
            Err(e) if e == CANCELLED => Err(CANCELLED.into()),
            Err(e) => Err(format!("Setup couldn't add the Pokémon from Brilliant Diamond: {e}")),
            Ok(()) => Ok(()),
        };
    }
    if beside_end.is_none() && free.is_some_and(|free| free < BDSP_READ_IN_PLACE) {
        let _ = std::fs::remove_dir_all(&bdwork);
        return Err(bdsp_space_message(false, BDSP_READ_IN_PLACE));
    }
    // The first way. A reading made beside is not made again; one that failed there takes the way back.
    let first = match beside_end {
        Some((_, done)) => done.map(|()| Vec::new()),
        None => {
            let mut read = python_cmd(work, "tools/letsgo/bdsp_import.py");
            read.arg("--read-in-place");
            sources(&mut read);
            run(cx, &mut read)
        }
    };
    // Models a stopped run left beside (D-1454) are gone on with where they are, then taken in.
    let left = bd_made_dir(dir).is_dir();
    let into = if left { bd_made_dir(dir) } else { dir.join("assets") };
    let _ = std::fs::remove_file(bd_made_list(dir));      // this run's own list, or none
    let result = match first {
        Ok(_) => {
            cx.activity(if moves_alone { "Making Brilliant Diamond's moves" } else { "Building Brilliant Diamond's Pokémon" }, Some(0.25));
            run(cx, &mut bd_build_cmd(work, kinds, &into))
        }
        Err(e) if e == CANCELLED => Err(CANCELLED.into()),
        Err(_) => {
            let reason = cx.stop.as_ref().and_then(|s| s.cause.clone()).map(|c| c.trim_start_matches("bdsp: ").to_string()).unwrap_or_else(|| "no reason was given".into());
            cx.log(&format!("Brilliant Diamond: reading the game files directly did not work ({reason}); unpacking instead"));
            let _ = std::fs::remove_dir_all(&bdwork);
            let need = bdsp_space(bd);
            if free.is_some_and(|free| free < need) {
                return Err(bdsp_space_message(true, need));
            }
            std::fs::create_dir_all(&bdwork).map_err(|e| e.to_string())?;
            cx.activity("Unpacking Brilliant Diamond and building its Pokémon (a quarter of an hour or more)", Some(0.0));
            let mut cmd = python_cmd(work, "tools/letsgo/bdsp_import.py");
            sources(&mut cmd);
            arg_hactool(&mut cmd, work);
            bd_kinds_args(&mut cmd, kinds);
            cmd.arg(&into);
            run(cx, &mut cmd)
        }
    };
    let _ = std::fs::remove_dir_all(&bdwork);
    let result = match result {
        Ok(_) if left => bd_take_made(dir, work, cx, run, false).map(|()| Vec::new()),
        Err(e) if left && e != CANCELLED => {
            // The failure's own cause is the one shown.
            let stop = cx.stop.take();
            let _ = bd_take_made(dir, work, cx, run, true);
            cx.stop = stop;
            Err(e)
        }
        other => other,
    };
    match result {
        Err(e) if e == CANCELLED => Err(CANCELLED.into()),
        Err(e) => Err(format!("Setup couldn't add the Pokémon from Brilliant Diamond: {e}")),
        Ok(_) => Ok(()),
    }
}

/// What was made in `bd_made_dir` goes into the game (`bdsp_import.py --take-made`); the folder is gone once it has. `failed`: the models' run did not end
/// well. With its list written (some kinds failed) what it names goes in, records and all, so the next run makes only the others; without one the run
/// died, and everything stays where it is for the next to go on from (D-1454).
fn bd_take_made(dir: &Path, work: &Path, cx: &mut Ctx, run: &mut BdRunner, failed: bool) -> Result<(), String> {
    if failed && !bd_made_list(dir).is_file() {
        return Ok(());
    }
    let mut take = python_cmd(work, "tools/letsgo/bdsp_import.py");
    take.arg("--take-made").arg(bd_made_dir(dir)).arg(dir.join("assets"));
    if failed {
        take.arg("--keep-records");
    }
    run(cx, &mut take)?;
    let _ = std::fs::remove_dir_all(bd_made_root(dir));
    Ok(())
}

/// What every way of making the models takes: the importer also records each model that is whole and takes up a stopped run's (goes_on.py, D-1454).
fn bd_kinds_args(cmd: &mut std::process::Command, kinds: Option<&[String]>) {
    cmd.env("FR3D_LETSGO_GOES_ON", "1");
    if moves_only(kinds) {
        cmd.arg("--moves");
    } else if let Some(kinds) = kinds {
        cmd.arg(format!("--kinds={}", kinds.join(",")));
        cmd.arg("--no-balls");
    }
}

/// The models made from the files read into the work folder, written under the assets folder `into`.
fn bd_build_cmd(work: &Path, kinds: Option<&[String]>, into: &Path) -> std::process::Command {
    let mut cmd = python_cmd(work, "tools/letsgo/bdsp_import.py");
    bd_kinds_args(&mut cmd, kinds);
    cmd.arg(work.join("bdsp").join("romfs")).arg(into);
    cmd
}

fn arg_hactool(cmd: &mut std::process::Command, work: &Path) {
    let mut a = std::ffi::OsString::from("--hactool=");
    a.push(work.join("importer/hactool/hactool.exe"));
    cmd.arg(a);
}

/// The disk refusal. `kept`: the unpacked files of the last run are there and are reused, so nothing is unpacked and the line says so.
fn letsgo_space_message(kept: bool, need: u64) -> String {
    let gb = need.div_ceil(1 << 30);
    if kept {
        return format!("There isn't enough free disk space. Let's Go needs about {gb} GB while its models are made; free up some space and try again.");
    }
    format!("There isn't enough free disk space. Let's Go needs about {gb} GB while it unpacks and is made; free up some space and try again.")
}

pub fn letsgo_space(lg: &LetsGo) -> u64 {
    letsgo_peak(letsgo_program(lg), false)
}

pub(crate) fn letsgo_program(lg: &LetsGo) -> u64 {
    lg.game.program.size + lg.update.as_ref().map_or(0, |u| u.program.size)
}

/// What the models take, the made world among them where its stage is one of Setup's (2.01 GB; an update makes it again over the work copy of the
/// game's own, which is that one folder).
fn letsgo_made(scripts: &[&str]) -> u64 {
    let moves = if scripts.contains(&"import_letsgo_effects.py") { LETSGO_MOVES } else { 0 };
    LETSGO_MADE + moves + if scripts.contains(&WORLD_SCRIPT) { 2_060 << 20 } else { 0 }
}

/// What the world stage asks of the PC before each step and each place (import_letsgo_world.py NEEDS): under it the stage stops.
const WORLD_NEEDS: u64 = 3 << 30;

/// What Setup says ahead of a run when the PC can give less memory (`free`, system::free_memory) than the world stage asks. None when
/// it can, or does not say.
pub(crate) fn world_memory_note(free: Option<u64>) -> Option<String> {
    let free = free.filter(|free| *free < WORLD_NEEDS)?;
    let gb = ((free * 10) >> 30) as f64 / 10.;      // (never rounded up to the figure it is short of)
    Some(format!("Making the world needs about 3 GB of free memory, and this PC has {gb:.1} GB free now. Close other programs (a browser, a game) before you start, or Setup stops while it makes the world."))
}

/// What Setup says of Let's Go once its files are chosen, `program` their program files' size.
pub(crate) fn letsgo_note(program: u64) -> String {
    let gb = letsgo_peak(program, false).div_ceil(1 << 30);
    // (what stays: the unpacked game, kept in the install, and what is made of it)
    let kept = (program + letsgo_made(&LETSGO_SCRIPTS)).div_ceil(1 << 30);
    format!("Unpacking the game and building its models takes half an hour or more, and needs about {gb} GB of free space while it unpacks and is made. Afterwards it uses about {kept} GB.")
}

/// The most Let's Go's import adds to the drive at one moment, from its parts. `program`: the game's and the update's program files; the unpacked
/// game is as large (4,282 MiB kept from 4,294 MiB of files). `kept`: the unpacked game of the last run is there already and is reused.
///   - at the unpack: the copies of the program files and the unpacked game beside them;
///   - while the models are made: the unpacked game (then kept in the install, moved, not copied) and what is made.
/// What is made then goes into the game by a rename on the same drive (`move_into_place`); to another drive it is copied, and that copy asks
/// for its own room (`replace_dir_with`).
fn letsgo_peak(program: u64, kept: bool) -> u64 {
    let (unpacking, unpacked) = if kept { (0, 0) } else { (2 * program, program) };
    unpacking.max(unpacked + letsgo_made(&LETSGO_SCRIPTS)) + LETSGO_SPARE
}

/// `existing`: the folder already held files (an update, a repair, or a kept save). Its copy step
/// can't be cancelled: stopping halfway would leave new and old game files mixed.
/// How many times, and how far apart, Setup tries to open the game's exe for writing before it says the game is running (a program that just ran it, or a scanner, may hold it
/// for a moment; C11 12-21: an update waited with no line in its log between writing its marker and recreating the log).
const IN_USE_TRIES: u32 = 5;
const IN_USE_GAP: std::time::Duration = std::time::Duration::from_secs(2);

/// One line, in the log when it is open and kept for it when it is not yet (and always in the trail).
fn say(cx: &mut Ctx, early: &mut Vec<String>, text: &str) {
    if cx.log.is_some() {
        cx.log(text);
    } else {
        trail(text);
        early.push(text.to_string());
    }
}

/// Everything `install_game` does before its log is recreated, each step with a line in the setup log first: the check of the game's exe (tried `tries` times, `gap` apart, each
/// failure saying what the system answered), the check of the folder, the folder's creation. An install folder that is already ours (it holds the game or Setup's marker) gets its log
/// before the first step, so a step that waits is the last line of a log that exists; any other folder gets it once its checks have passed (Setup writes nothing into a
/// folder that is someone else's). `setup-log.txt` is the log; the lines said before it exists are written to its head.
fn prepare_folder(dir: &Path, cx: &mut Ctx, tries: u32, gap: std::time::Duration) -> Result<(), String> {
    let log_path = dir.join("setup-log.txt");
    let mut early: Vec<String> = Vec::new();
    if dir.join(GAME_EXE).exists() || dir.join(system::MARKER).exists() {
        cx.log = File::create(&log_path).ok();
        cx.st.lock().unwrap().log_path = Some(log_path.clone());
    }
    say(cx, &mut early, "checking the install folder");
    say(cx, &mut early, "checking that the game's exe is not running");
    let exe = dir.join(GAME_EXE);
    for attempt in 1..=tries {
        match system::exe_held(&exe) {
            None => break,
            Some(why) if attempt < tries => {
                say(cx, &mut early, &format!("the game's exe cannot be opened for writing ({why}); a program that ran it a moment ago or a scanner may still hold it; trying again (try {attempt} of {tries})"));
                std::thread::sleep(gap);
            }
            Some(why) => {
                say(cx, &mut early, &format!("the game's exe still cannot be opened for writing after {tries} tries ({why})"));
                return Err(format!("{APP_NAME} is running. Close the game and try again."));
            }
        }
    }
    say(cx, &mut early, "checking that the folder holds only this game's or Setup's files");
    // The same check the window makes before Next, so an unattended run can't fill someone
    // else's folder either.
    if !system::folder_is_ours_or_empty(dir) {
        return Err(format!("{} already has other files in it. Choose an empty or new folder.", dir.display()));
    }
    say(cx, &mut early, "making the install folder if it is not there");
    std::fs::create_dir_all(dir).map_err(|_| format!("Setup can't create the folder {}. Choose another folder.", dir.display()))?;
    if cx.log.is_none() {
        cx.log = File::create(&log_path).ok();
        cx.st.lock().unwrap().log_path = Some(log_path);
        for line in &early {
            if let Some(f) = cx.log.as_mut() {
                let _ = writeln!(f, "{line}");
            }
        }
    }
    Ok(())
}

fn install_game(plan: &Plan, cx: &mut Ctx, existing: bool) -> Result<(), String> {
    let dir = &plan.dir;
    prepare_folder(dir, cx, IN_USE_TRIES, IN_USE_GAP)?;
    cx.log(&format!("{APP_NAME} setup log. Install folder: {}", dir.display()));
    // What the update could not add again from remembered files (BUG-6d8abaac): in the log, not only in the window.
    for line in crate::choices::not_added_log(&plan.not_added_again) {
        cx.log(&line);
    }

    cx.activity("Copying the game", Some(0.));
    trail("opening the game files in Setup");
    let mut archive = plan.source.open()?;
    let total = payload::size_of(&mut archive, "game/").max(1);
    let cancel = cx.cancel;
    let st = cx.st.clone();
    let repaint = cx.repaint;
    // BL-2891: what an older version put here that this one no longer ships goes first (its list says
    // which files were its own; an install from before the list has none, and nothing is removed).
    let new_files = payload::files(&mut archive, "game/");
    if let Ok(text) = std::fs::read_to_string(dir.join(system::FILE_LIST)) {
        let old: Vec<String> = text.lines().map(str::to_owned).filter(|l| !l.is_empty()).collect();
        let gone = payload::dropped(&old, &new_files);
        let removed = payload::remove_dropped(dir, &gone);
        cx.log(&format!("removed {removed} of {} files the older version had and this one does not", gone.len()));
    }
    // The player's settings and save stay as they are on an update.
    payload::extract(&mut archive, "game/", dir, |rel| rel == "config.ini", |done| {
        st.lock().unwrap().fraction = Some(done as f32 / total as f32);
        repaint();
        existing || !cancel.load(Ordering::Relaxed)
    })
    .map_err(|e| if e == CANCELLED { e } else { cx_err("copying the game", &e) })?;
    let names = payload_top_names(&mut archive);
    std::fs::write(dir.join(system::MARKER), names.join("\n") + "\n").map_err(|e| cx_err("copying the game", &e.to_string()))?;
    std::fs::write(dir.join(system::FILE_LIST), new_files.join("\n") + "\n").map_err(|e| cx_err("copying the game", &e.to_string()))?;
    cx.log("game files copied");

    // Keep a copy of this setup in the game folder so files can be added (or the game removed) later.
    let me = std::env::current_exe().map_err(|e| e.to_string())?;
    let installed = dir.join(SETUP_EXE);
    if !same_file(&me, &installed) && plan.source.path == me {
        std::fs::copy(&me, &installed).map_err(|_| {
            format!("Setup couldn't update its copy in {}. Close any other FireRed Reforged 3D Setup window and try again.", dir.display())
        })?;
    }
    if let Some(full) = plan.fullscreen {
        system::set_config(dir, "fullscreen", if full { "1" } else { "0" })?;
    }
    Ok(())
}

/// BUG-edbf03ba: what went wrong with a file Setup copies or reads, said as what it was (`e`'s own cause), not as one
/// guess for every cause. `what` names the file as the player knows it ("Your FireRed file"). Only a file that cannot be
/// found says anything about a drive; the others say the disk is full, that access is denied, that another program holds the
/// file, or else give the system's own words.
fn file_failure(what: &str, e: &std::io::Error) -> String {
    use std::io::ErrorKind::{NotFound, PermissionDenied};
    // ERROR_SHARING_VIOLATION 32, ERROR_LOCK_VIOLATION 33; ERROR_HANDLE_DISK_FULL 39, ERROR_DISK_FULL 112 (std's StorageFull is newer than some toolchains)
    match (e.kind(), e.raw_os_error()) {
        (_, Some(39 | 112)) => format!("There isn't enough room on the disk to copy {}. Free some space and try again.", what.to_lowercase()),
        (_, Some(32 | 33)) => format!("{what} is in use by another program. Close that program and try again."),
        (NotFound, _) => format!("{what} can't be found. Was it moved or renamed, or is it on a drive that's no longer connected?"),
        (PermissionDenied, _) => format!("Windows won't let Setup open {}: access is denied. Copy it to another folder and choose it again.", what.to_lowercase()),
        _ => format!("{what} can't be read ({e}). Try copying it to another folder and choosing it again."),
    }
}

fn cx_err(what: &str, detail: &str) -> String {
    format!("Something went wrong while {what}. Make sure the disk isn't full and try again. ({detail})")
}

fn same_file(a: &Path, b: &Path) -> bool {
    match (a.canonicalize(), b.canonicalize()) {
        (Ok(a), Ok(b)) => a == b,
        _ => false,
    }
}

fn prepare_tools(plan: &Plan, work: &Path, cx: &mut Ctx) -> Result<(), String> {
    cx.activity("Getting the import tools ready", Some(0.));
    let _ = std::fs::remove_dir_all(work);
    std::fs::create_dir_all(work).map_err(|e| cx_err("preparing the import tools", &e.to_string()))?;
    let mut archive = plan.source.open()?;
    let total = payload::size_of(&mut archive, "importer/").max(1);
    let (st, repaint, cancel) = (cx.st.clone(), cx.repaint, cx.cancel);
    payload::extract(&mut archive, "importer/", &work.join("importer"), |_| false, |done| {
        st.lock().unwrap().fraction = Some(done as f32 / total as f32);
        repaint();
        !cancel.load(Ordering::Relaxed)
    })
    .map_err(|e| if e == CANCELLED { e } else { cx_err("preparing the import tools", &e) })?;
    std::fs::create_dir_all(repo(work).join("rust-prototype/data")).map_err(|e| e.to_string())?;
    cx.log("import tools ready");
    Ok(())
}

fn repo(work: &Path) -> PathBuf {
    work.join("importer").join("repo")
}

fn python(work: &Path) -> PathBuf {
    work.join("importer").join("python").join("python.exe")
}

/// Runs a helper program with no window, appending its output to the log (scrubbed of anything
/// that looks like key material). Returns a plain error when it fails.
fn run_tool(cmd: &mut std::process::Command, cx: &mut Ctx, scrub_keys: bool) -> Result<(), String> {
    run_tool_with(cmd, cx, scrub_keys, |_, _| {}).map(|_| ())
}

/// `run_tool`, calling `tick(cx, output_so_far_path)` about once a second while the tool runs,
/// so long steps can show real progress. Returns the output's last lines (scrubbed) once the tool has
/// ended: a result a tool prints as its very last line is read from these, never from a tick, which
/// may not come again after it.
fn run_tool_with(cmd: &mut std::process::Command, cx: &mut Ctx, scrub_keys: bool, tick: impl FnMut(&Ctx, &str)) -> Result<Vec<String>, String> {
    run_tool_beside(cmd, cx, scrub_keys, tick, &mut BdBeside::Off)
}

/// How long the last lines of an ended helper are waited for, and again after its tree is ended.
const READERS_GRACE: Duration = Duration::from_secs(5);

/// A helper program Setup started and owns: its process tree, the pipes it is read through (scrubbed line by line in memory) and what it printed.
/// Whoever started it ends it: `kill` here, never the helper itself and never a thread waiting on it (BD-beside: a process waiting for ever for one
/// it started stopped Setup once, 55b402a9ae).
struct Tool {
    child: std::process::Child,
    tree: Option<system::ProcessTree>,
    out: Arc<Mutex<ToolOutput>>,
    readers: Vec<std::thread::JoinHandle<()>>,
    seen_work: (u64, (u64, u64)),
}

/// What a helper that ended with a failure leaves: the words for the part and the `Stop` (the helper's last error line).
struct ToolFailed {
    message: String,
    stop: Stop,
}

impl Tool {
    fn start(cmd: &mut std::process::Command, cx: &mut Ctx, scrub_keys: bool) -> Result<Tool, String> {
        // Output is read through pipes and scrubbed line by line in memory: the raw text (hactool's
        // can name keys) never touches the disk, even if setup is killed.
        let out = Arc::new(Mutex::new(ToolOutput::default()));
        cmd.stdout(std::process::Stdio::piped()).stderr(std::process::Stdio::piped()).stdin(std::process::Stdio::null());
        cx.log(&format!("> {:?} {:?}", cmd.get_program(), cmd.get_args().map(|a| a.to_string_lossy().into_owned()).collect::<Vec<_>>()));
        let mut child = cmd.spawn().map_err(|e| format!("could not start a helper program ({e})"))?;
        // Joined right after it starts, before it can start programs of its own.
        let tree = system::ProcessTree::adopt(&child);
        let readers: Vec<_> = [
            child.stdout.take().map(|s| Box::new(s) as Box<dyn Read + Send>),
            child.stderr.take().map(|s| Box::new(s) as Box<dyn Read + Send>),
        ]
        .into_iter()
        .flatten()
        .map(|pipe| {
            let out = out.clone();
            std::thread::spawn(move || {
                let mut reader = std::io::BufReader::new(pipe);
                let mut raw = Vec::new();
                while std::io::BufRead::read_until(&mut reader, b'\n', &mut raw).is_ok_and(|n| n > 0) {
                    let line = String::from_utf8_lossy(&raw).trim_end().to_string();
                    raw.clear();
                    out.lock().unwrap().push(if scrub_keys { scrub(&line) } else { line });
                }
            })
        })
        .collect();
        Ok(Tool { child, tree, out, readers, seen_work: (0, (0, 0)) })
    }

    /// One look: the exit status when it has ended, else None. Still working: a new line, processor time used, or bytes written since the last look
    /// (Setup's no-progress watch counts each of these as progress).
    fn look(&mut self, cx: &Ctx) -> Result<Option<std::process::ExitStatus>, String> {
        if let Some(status) = self.child.try_wait().map_err(|e| e.to_string())? {
            return Ok(Some(status));
        }
        let work = (self.out.lock().unwrap().lines, self.tree.as_ref().map_or((0, 0), system::ProcessTree::activity));
        if work != self.seen_work {
            cx.pulse(work.0 - self.seen_work.0);
            self.seen_work = work;
        }
        Ok(None)
    }

    /// The pipes' last lines, once the helper has ended. A program the helper left behind can still hold the pipes (its own child that outlived it): then the
    /// readers never end and Setup waited for ever, deaf to Stop. So: a few seconds for the last lines, then the helper's tree is ended (that closes the
    /// pipes) and a few seconds more; a reader still not done is let go (the lines read so far are kept).
    fn read_to_the_end(&mut self) {
        let wait = |readers: &[std::thread::JoinHandle<()>], limit: Duration| {
            let began = std::time::Instant::now();
            while readers.iter().any(|r| !r.is_finished()) && began.elapsed() < limit {
                std::thread::sleep(Duration::from_millis(20));
            }
            readers.iter().all(|r| r.is_finished())
        };
        let readers = std::mem::take(&mut self.readers);
        if !wait(&readers, READERS_GRACE) {
            match &self.tree {
                Some(tree) => tree.kill(),
                None => drop(self.child.kill()),
            }
            wait(&readers, READERS_GRACE);
        }
        for r in readers {
            if r.is_finished() {
                let _ = r.join();
            }
        }
    }

    /// Ends the helper and its tree and waits for it.
    fn kill(&mut self) {
        match &self.tree {
            Some(tree) => tree.kill(),
            None => drop(self.child.kill()),
        }
        let _ = self.child.wait();
    }

    /// The helper has ended with `status`: its pipes are read to their end, its lines are counted and logged, and a failure is returned with its `Stop`.
    fn end(mut self, cx: &mut Ctx, status: std::process::ExitStatus) -> Result<Vec<String>, ToolFailed> {
        self.read_to_the_end();
        // The pipes are read to their end now: a step that printed and ended between two looks has its lines counted too.
        let printed = self.out.lock().unwrap().lines;
        if printed != self.seen_work.0 {
            cx.pulse(printed - self.seen_work.0);
        }
        log_progress(cx, &self.out);
        let lines: Vec<String> = std::mem::take(&mut self.out.lock().unwrap().tail).into();
        for line in &lines {
            cx.log(line);
        }
        if status.success() {
            return Ok(lines);
        }
        // A helper that ended with exit code 3 and named the maps that stopped made all the others: Setup goes on, says each in its log, and the notes do not
        // call those maps up to date (the next update makes them again). A failure that is no map's own ends as it did.
        let stopped: Vec<String> = std::mem::take(&mut self.out.lock().unwrap().stopped);
        if status.code() == Some(EXIT_STOPPED) && !stopped.is_empty() {
            for line in &stopped {
                cx.log(line);
            }
            cx.stopped = stopped.iter().filter_map(|l| stopped_map(l)).collect();
            cx.log(&format!("{} map(s) not whole: made again by the next update", cx.stopped.len()));
            return Ok(lines);
        }
        // The stop stays a stop: the helper's last error line is kept and logged so the failed part can name it (the v0.20.0 Setup failed on a player's PC
        // with no line in the result or the log that said why).
        let stop = Stop { cause: stop_cause(&lines), script: failed_script(&lines), stages: self.out.lock().unwrap().stages.join("\n") };
        if let Some(cause) = &stop.cause {
            cx.log(&format!("STOPPED: {cause}"));
        }
        Err(ToolFailed { message: format!("helper exit code {}", status.code().unwrap_or(-1)), stop })
    }
}

impl Drop for Tool {
    /// A helper still running when its owner lets go of it (an early return, a panic) is ended with it: nothing is left running on the player's PC.
    fn drop(&mut self) {
        if self.child.try_wait().ok().flatten().is_none() {
            self.kill();
        }
    }
}

/// `run_tool_with` with a second helper beside it (Brilliant Diamond's import, started and read by `BdBeside`): looked at on every round of the main
/// helper's loop, by the same thread, so nothing waits on anything. A cancel ends both. The second runs on whatever becomes of the main one: its own
/// part takes it up (`BdBeside::finish`).
fn run_tool_beside(cmd: &mut std::process::Command, cx: &mut Ctx, scrub_keys: bool, mut tick: impl FnMut(&Ctx, &str), beside: &mut BdBeside) -> Result<Vec<String>, String> {
    cx.stop = None;
    cx.stopped.clear();
    let mut tool = Tool::start(cmd, cx, scrub_keys)?;
    let mut polls = 0u32;
    let status = loop {
        if let Some(status) = tool.look(cx)? {
            break status;
        }
        if cx.cancelled() {
            tool.kill();
            beside.end();
            log_progress(cx, &tool.out);
            return Err(CANCELLED.into());
        }
        log_progress(cx, &tool.out);
        polls += 1;
        if polls % 5 == 0 {
            let seen = tool.out.lock().unwrap().progress_text();
            tick(cx, &seen);
            beside.look(cx, &seen);
        }
        std::thread::sleep(Duration::from_millis(200));
    };
    match tool.end(cx, status) {
        Ok(lines) => Ok(lines),
        Err(failed) => {
            // Brilliant Diamond's run goes on: its models go into the game whatever became of Let's Go.
            cx.stop = Some(failed.stop);
            Err(failed.message)
        }
    }
}

/// Brilliant Diamond's whole import beside the Let's Go importer (bd-models-beside): the reading of its game files (`bdsp_import.py --read-in-place`)
/// and then every model, into `.setup-cache/bdsp-made` in the install (`bd_made_dir`), never into the game's assets or a folder Let's Go replaces. Its part takes it up when
/// Let's Go's has ended: what was made is moved into the game (`--take-made`). One thread (Setup's) owns both helpers: it looks at this one on every
/// round of the Let's Go helper's loop and ends it on a stop; neither helper waits for the other, and a Let's Go import that fails leaves this one
/// running. It starts only once the importer has begun its first stage and only with room on the disk for both. The two share their memory claims
/// (`work/claims`, par.py), and while Let's Go runs (`work/letsgo-runs`) few of Brilliant Diamond's models are made at once.
enum BdBeside {
    /// Nothing beside: Brilliant Diamond's part does it all as it does without Let's Go.
    Off,
    /// To start when the importer has begun, if `room` bytes are free by then.
    Waiting { read: std::process::Command, build: std::process::Command, room: u64, work: PathBuf },
    Reading { tool: Tool, build: std::process::Command, work: PathBuf, began: std::time::Instant },
    Building { tool: Tool, work: PathBuf, began: std::time::Instant },
    /// Ended: Ok, or the failure with what the helper printed last; `built` is false when it was the reading that failed.
    Done { built: bool, end: Result<(), ToolFailed>, work: PathBuf },
}

/// The setup log's lines for one side's models, its start and its end in minutes (D-1466).
fn models_began(cx: &mut Ctx, who: &str) -> std::time::Instant {
    cx.mark(&format!("models clock: {who} began"));
    std::time::Instant::now()
}

fn models_ended(cx: &mut Ctx, who: &str, began: std::time::Instant) {
    cx.mark(&format!("models clock: {who} ended, {:.1} min", began.elapsed().as_secs_f32() / 60.0));
}

fn models_clock<T>(cx: &mut Ctx, who: &str, f: impl FnOnce(&mut Ctx) -> T) -> T {
    let began = models_began(cx, who);
    let out = f(cx);
    models_ended(cx, who, began);
    out
}

/// The file that says Let's Go's import is running, and the folder of the two importers' memory claims (par.py BESIDE_ENV, CLAIMS_ENV).
fn letsgo_runs_file(work: &Path) -> PathBuf {
    work.join("letsgo-runs")
}

fn claims_dir(work: &Path) -> PathBuf {
    work.join("claims")
}

/// Where the models made beside Let's Go wait for its end: an assets folder of its own, in the install so that a stopped Setup leaves it to the
/// next one, records and all (D-1454). Gone once they are in the game.
fn bd_made_dir(install: &Path) -> PathBuf {
    bd_made_root(install).join("assets")
}

/// `bd_made_dir`'s folder: laid out as an install, so that the records in it are cleared by the same rule as the game's (`goes_on::bd_begin`: other game
/// files, or the kinds a row added since names).
fn bd_made_root(install: &Path) -> PathBuf {
    install.join(crate::romfs_cache::FOLDER).join("bdsp-made")
}

fn bd_begin_made(install: &Path, files: &str) {
    crate::goes_on::bd_begin(&bd_made_root(install), files);
}

/// The list the models' run writes into `bd_made_dir` as it ends.
fn bd_made_list(install: &Path) -> PathBuf {
    bd_made_dir(install).join("models").join("slice-models.json")
}

impl BdBeside {
    /// Whether Brilliant Diamond's import runs, or will, beside the importer.
    fn live(&self) -> bool {
        matches!(self, BdBeside::Waiting { .. } | BdBeside::Reading { .. } | BdBeside::Building { .. })
    }

    /// The importer's output `seen` says whether it has begun ("== <script>"): then the reading starts, and after it the models.
    fn look(&mut self, cx: &mut Ctx, seen: &str) {
        if !matches!(self, BdBeside::Waiting { .. }) {
            // A helper that cannot be looked at is left to the part, which looks again.
            let _ = self.step(cx);
            return;
        }
        if !seen.lines().any(|l| l.starts_with("== ")) {
            return;
        }
        let BdBeside::Waiting { mut read, build, room, work } = std::mem::replace(self, BdBeside::Off) else { return };
        if system::free_space(&work).is_some_and(|free| free < room) {
            cx.log("Brilliant Diamond: not enough room to make its models beside Let's Go's import; they are made after");
            return;
        }
        cx.mark("Brilliant Diamond: reading its game files and making its models, beside Let's Go's import");
        if let Ok(tool) = Tool::start(&mut read, cx, true) {
            let began = models_began(cx, "Brilliant Diamond");
            *self = BdBeside::Reading { tool, build, work, began };
        }
    }

    /// One look at the helper that runs: its progress is logged, a reading that ended well hands over to the models, an end is kept.
    fn step(&mut self, cx: &mut Ctx) -> Result<(), String> {
        let status = match self {
            BdBeside::Reading { tool, .. } | BdBeside::Building { tool, .. } => {
                log_progress(cx, &tool.out);
                tool.look(cx)?
            }
            _ => return Ok(()),
        };
        let Some(status) = status else { return Ok(()) };
        match std::mem::replace(self, BdBeside::Off) {
            BdBeside::Reading { tool, mut build, work, began } => match tool.end(cx, status) {
                // A models' run that cannot start leaves it all to the part.
                Ok(_) => {
                    if let Ok(tool) = Tool::start(&mut build, cx, true) {
                        *self = BdBeside::Building { tool, work, began };
                    }
                }
                Err(failed) => {
                    models_ended(cx, "Brilliant Diamond", began);
                    *self = BdBeside::Done { built: false, end: Err(failed), work };
                }
            },
            BdBeside::Building { tool, work, began } => {
                let end = tool.end(cx, status).map(|_| ());
                models_ended(cx, "Brilliant Diamond", began);
                *self = BdBeside::Done { built: true, end, work };
            }
            other => *self = other,
        }
        Ok(())
    }

    /// Stops it (Setup was stopped, or there is no room for both): the helper and its tree end here.
    fn end(&mut self) {
        if let BdBeside::Reading { tool, .. } | BdBeside::Building { tool, .. } = self {
            tool.kill();
        }
        if self.live() {
            *self = BdBeside::Off;
        }
    }

    /// The Brilliant Diamond part takes it up, Let's Go's import having ended: None when nothing ran beside, else whether the models' run was made and
    /// how it ended, waited for in rounds of 200 ms that look at the stop and show how far it is. A failure leaves its stop in `cx.stop`.
    fn finish(&mut self, cx: &mut Ctx) -> Option<(bool, Result<(), String>)> {
        if let BdBeside::Reading { work, .. } | BdBeside::Building { work, .. } | BdBeside::Done { work, .. } = self {
            // Let's Go's import is over: the models are made as fast as the memory allows from here.
            let _ = std::fs::remove_file(letsgo_runs_file(work));
        }
        loop {
            match self {
                BdBeside::Off | BdBeside::Waiting { .. } => return None,
                BdBeside::Done { .. } => break,
                BdBeside::Reading { .. } | BdBeside::Building { .. } => {
                    let built = matches!(self, BdBeside::Building { .. });
                    if cx.cancelled() {
                        self.end();
                        return Some((built, Err(CANCELLED.into())));
                    }
                    if let Err(e) = self.step(cx) {
                        self.end();
                        return Some((built, Err(e)));
                    }
                    if let BdBeside::Building { tool, .. } = self {
                        let seen = tool.out.lock().unwrap().progress_text();
                        if let Some((text, fraction)) = bdsp_bar(&seen) {
                            cx.activity(&text, Some(fraction));
                        }
                    }
                    if !matches!(self, BdBeside::Done { .. }) {
                        std::thread::sleep(Duration::from_millis(200));
                    }
                }
            }
        }
        let BdBeside::Done { built, end, .. } = std::mem::replace(self, BdBeside::Off) else { return None };
        Some((built, end.map_err(|failed| {
            cx.stop = Some(failed.stop);
            failed.message
        })))
    }
}

/// What a helper program that ended with a failure printed: the line that says why (`stop_cause`), the script of the stage that failed
/// (`failed_script`) and the "== <script>" stage lines.
#[derive(Clone, Debug, Default, PartialEq)]
struct Stop {
    cause: Option<String>,
    script: Option<String>,
    stages: String,
}

/// The script of the stage that failed, as import_all.py's own `subprocess.CalledProcessError` line names it
/// ("... Command '['import_letsgo_rooms.py', ...' returned non-zero exit status 1."). import_all.py runs some stages at the same time, so the stage
/// that began and did not end is not always the one that failed: this line is.
fn failed_script(lines: &[String]) -> Option<String> {
    let line = lines.iter().rev().find(|l| l.trim().starts_with("subprocess.CalledProcessError: Command '['"))?;
    let rest = line.trim().strip_prefix("subprocess.CalledProcessError: Command '['")?;
    rest.split('\'').next().filter(|s| !s.is_empty()).map(str::to_string)
}

/// Whether a line is a count of how far a stage has come ("rooms: <room> (3 of 252)"), which is progress and never the reason for a stop.
fn is_count(line: &str) -> bool {
    let Some(open) = line.rfind(" (") else { return false };
    let Some(inner) = line[open + 2..].strip_suffix(')') else { return false };
    inner.split_once(" of ").is_some_and(|(a, b)| !a.is_empty() && !b.is_empty() && a.bytes().all(|c| c.is_ascii_digit()) && b.bytes().all(|c| c.is_ascii_digit()))
}

/// The line of a failed helper's output that says why it stopped. import_all.py runs stages (some at the same time), each prints its own message
/// and ends with a code, and import_all.py then prints a traceback of its own that ends in `subprocess.CalledProcessError`; a killed stage may still
/// print a line after the failing one. So, in this order: (1) the last line of the last Python traceback that is not import_all.py's own ("KeyError:
/// ..."): a stage prints many ordinary lines with its own prefix, so an exception comes first; (2) the last line the failed stage printed with its
/// own prefix ("rooms: <room>: ...", the stage's name before a colon) that is not a count; (3) the last line that is not blank, a stage or progress line, or the chrome of a traceback. Folder names are hidden (`hide_paths`), control
/// characters become spaces, the line is cut at 300 characters.
fn stop_cause(lines: &[String]) -> Option<String> {
    let chrome = |l: &str| {
        let t = l.trim();
        t.is_empty()
            || l.starts_with(' ')
            || l.starts_with('\t')
            || t.starts_with("Traceback (most recent call last)")
            || t.starts_with("During handling of the above exception")
            || t.starts_with("The above exception was the direct cause")
            || t.starts_with("subprocess.CalledProcessError")
            || t.starts_with("== ")
            || t.starts_with("field: ")
            || t.starts_with("field memory: ")
            || is_world_progress(t)
            || (t.starts_with("pokemon ") && t.contains('/'))
            || is_count(t)
    };
    // (2) The failed stage's own message (used when no stage traceback exists: a stage that ends with SystemExit prints none).
    let own = failed_script(lines)
        .and_then(|script| script.strip_prefix("import_letsgo_").and_then(|r| r.strip_suffix(".py")).map(|stem| format!("{stem}: ")))
        .and_then(|prefix| lines.iter().rev().find(|l| l.starts_with(&prefix) && !is_count(l.trim())));
    // (1) The last traceback that is not import_all.py's: its first unindented line after the indented frames.
    let from_traceback = || {
        let mut found: Option<&String> = None;
        let mut i = 0;
        while i < lines.len() {
            if lines[i].trim().starts_with("Traceback (most recent call last)") {
                let mut j = i + 1;
                let mut ours = false;
                while j < lines.len() && (lines[j].starts_with(' ') || lines[j].starts_with('\t')) {
                    ours |= lines[j].contains("import_all.py");
                    j += 1;
                }
                if !ours && j < lines.len() && !chrome(lines[j].as_str()) {
                    found = Some(&lines[j]);
                }
                i = j;
            } else {
                i += 1;
            }
        }
        found
    };
    let line = from_traceback().or(own).or_else(|| lines.iter().rev().find(|l| !chrome(l.as_str())))?;
    Some(hide_paths(line.trim()).chars().map(|c| if c.is_control() { ' ' } else { c }).take(300).collect())
}

/// A line with every folder or file path in it hidden, so a player's name in a folder never goes into the result or the log, whatever spaces the
/// folder names hold: from the first place a path begins (a drive such as `C:\` or `C:/`, two backslashes, or `/Users/`) to the last `\` or `/`
/// of the line becomes "[path]/", so only the last file name and what comes after it stay.
fn hide_paths(line: &str) -> String {
    let chars: Vec<char> = line.chars().collect();
    let starts = |i: usize| {
        let prev_word = i > 0 && chars[i - 1].is_alphanumeric();
        let drive = !prev_word && chars[i].is_ascii_alphabetic() && chars.get(i + 1) == Some(&':') && matches!(chars.get(i + 2).copied(), Some('\\') | Some('/'));
        let share = chars[i] == '\\' && chars.get(i + 1) == Some(&'\\');
        let users = chars[i] == '/' && chars[i..].iter().take(7).collect::<String>() == "/Users/";
        drive || share || users
    };
    let Some(first) = (0..chars.len()).find(|&i| starts(i)) else { return line.to_string() };
    let last = (first..chars.len()).rev().find(|&i| chars[i] == '\\' || chars[i] == '/').unwrap_or(first);
    let mut out: String = chars[..first].iter().collect();
    out.push_str("[path]/");
    out.extend(&chars[last + 1..]);
    out
}

const UNEXPECTED_STOP: &str = "Setup stopped unexpectedly. Run Setup again; what happened is written in its log.";

/// The player's message when the Let's Go importer stopped: the sentence it always was, and the area the stage that failed builds, in plain words
/// ("It stopped while building the rooms."). The stage is the one import_all.py names as failed (some run at the same time); when it names none, the
/// stage that began and did not end; the sentence alone when no stage began.
fn letsgo_stop_message(stop: Option<&Stop>, scripts: &[&str]) -> String {
    let base = "Setup couldn't build the Let's Go models from your game files.";
    let named = stop.and_then(|s| s.script.as_deref()).and_then(|script| STAGES.iter().find(|(file, _)| *file == script)).map(|(_, area)| *area);
    let area = named.or_else(|| stop.and_then(|s| letsgo_stage_of(&s.stages, scripts, false)).map(|(_, area)| area));
    // A stop for memory or a full disk is no fault of the player's files: it says what it was and what to do.
    let cause = stop.and_then(|s| s.cause.as_deref()).unwrap_or_default();
    let building = area.unwrap_or("Let's Go");
    if stop.and_then(|s| s.script.as_deref()) == Some(WORLD_SCRIPT) && cause.starts_with("FileNotFoundError") {
        return "A file the world is made from is missing from your Let's Go game. Check that the game and its update are complete, then run Setup again.".to_string();
    }
    if cause.starts_with("MemoryError") || cause.contains("ran out of memory") {
        return format!("Setup ran out of memory while building the {building}. Close other programs and run Setup again.").replace("the Let's Go.", "Let's Go.");
    }
    if cause.contains("No space left on device") || cause.contains("[Errno 28]") || cause.contains("[WinError 112]") {
        return format!("The disk filled up while Setup was building the {building}. Free some space and run Setup again.").replace("the Let's Go.", "Let's Go.");
    }
    match area {
        Some(area) => format!("{base} It stopped while building the {area}.").replace("the the ", "the "),
        None => base.to_string(),
    }
}

/// The helper's own progress lines (a stage starting and ending, each scenery area as it begins and as it is made, each Pokemon kind) go into the setup log as they come, with the seconds
/// since setup began, so a slow import and a stuck one look different in it: a long step shows its lines moving, a stuck one shows none. All of its
/// output (the last 400 lines, progress lines included) is still logged when it ends, as before.
fn log_progress(cx: &mut Ctx, out: &Mutex<ToolOutput>) {
    let fresh = std::mem::take(&mut out.lock().unwrap().fresh);
    for line in fresh {
        cx.mark(&format!("progress: {}", with_minutes(&line)));
    }
}

/// D-1466: a line that ends a step with its seconds says its minutes too, so where the time went is read off the log.
fn with_minutes(line: &str) -> String {
    let timed = line.starts_with("field clock: ") || line.starts_with("rooms slowest: step ") || (line.starts_with("== ") && line.contains(" took "));
    let seconds = line.strip_suffix(" s").and_then(|rest| rest.rsplit_once(' ')).and_then(|(_, n)| n.parse::<f64>().ok());
    match seconds.filter(|_| timed) {
        Some(seconds) => format!("{line} ({:.1} min)", seconds / 60.0),
        None => line.to_string(),
    }
}

/// D-1466: the lines besides the progress ones that say where a run's time and memory went: the step clocks, the slowest rooms,
/// the gates' timing, the memory shares and a unit made again after it ran out of memory.
fn is_time_line(line: &str) -> bool {
    ["field clock: ", "models clock: ", "rooms slowest: ", "memory share: ", "field key: "].iter().any(|p| line.starts_with(p))
        || line.contains(" timing: ")
        || line.contains(" by the run that stopped")
        || line.ends_with(" ran out of memory: made again alone")
}

/// The start of the line an importer says for each map (or room) whose own rule stopped while the others were made, and the exit code it then ends with.
const STOPPED_MAP: &str = "STOPPED MAP ";
const EXIT_STOPPED: i32 = 3;

/// The areas of `group` the helper named as stopped: the rooms importer says step "rooms", every other step is the scenery's.
fn stopped_of(group: &str, stopped: &[(String, String)]) -> Vec<String> {
    let of = |step: &str| if step == "rooms" { "letsgo_rooms" } else if step == "world" || step.starts_with("world ") { "letsgo_world" } else { "letsgo_scenery" };
    stopped.iter().filter(|(_, step)| of(step) == group).map(|(name, _)| name.clone()).collect()
}

/// The (map, step) a "STOPPED MAP <map>: step <step>: <error>" line names.
fn stopped_map(line: &str) -> Option<(String, String)> {
    let rest = line.strip_prefix(STOPPED_MAP)?;
    let (name, rest) = rest.split_once(": step ")?;
    let step = rest.split_once(": ").map_or(rest, |(s, _)| s);
    Some((name.trim().to_string(), step.trim().to_string()))
}

/// What a helper printed, already scrubbed: the last 400 lines (where failures are reported), every "== <stage>"
/// line import_all.py prints, and the last "field: <area> (n of N)" and "pokemon <n>/<total> <key>: ..." lines, for
/// progress.
#[derive(Default)]
struct ToolOutput {
    tail: std::collections::VecDeque<String>,
    stages: Vec<String>,
    /// Every "STOPPED MAP <map>: step <step>: <error>" line printed (the tail keeps only the last 400).
    stopped: Vec<String>,
    /// Every line printed so far (the tail keeps only the last 400).
    lines: u64,
    /// The progress lines printed since the last look, for `log_progress` to write to the setup log as they come.
    fresh: Vec<String>,
    /// The last "field: <area> (n of N)" line the scenery importer printed.
    field: String,
    /// Whether a "field: wet rules <map> (n of N)" line has come: the water pass has begun.
    water_seen: bool,
    /// The last "pokemon <n>/<total> <key>: ..." line the Pokémon importer printed.
    pokemon: String,
    /// The last "bdsp: variant <n>/<total> <key>: ..." line the Brilliant Diamond importer printed.
    bdsp: String,
    /// The last line saying where the Brilliant Diamond importer is outside its variants: its game files opened, the balls.
    bdsp_phase: String,
    /// The world stage's last "world: step <k> of <n>: <words>" line, and its last "world: place <n> of <N>" one.
    world_step: String,
    world_place: String,
}

/// Whether a line says where the world stage is.
fn is_world_progress(line: &str) -> bool {
    line.starts_with("world: step ") || line.starts_with("world: place ")
}

/// Whether a line is one of the Brilliant Diamond importer's progress lines.
fn is_bdsp_progress(line: &str) -> bool {
    line.starts_with("bdsp: variant ") || line == "bdsp: balls" || line.starts_with("bdsp: balls (") || line.starts_with("bdsp: game files ")
}

impl ToolOutput {
    fn push(&mut self, line: String) {
        self.lines += 1;
        if line.starts_with("== ") || line.starts_with("field: ") || line.starts_with("field memory: ") || (line.starts_with("pokemon ") && line.contains('/')) || is_bdsp_progress(&line) || is_world_progress(&line) || is_time_line(&line) {
            self.fresh.push(line.clone());
        }
        if line.starts_with("== ") {
            self.stages.push(line.clone());
        }
        // The importer names a stopped map the moment it stops and again in its report at the end: one map once.
        if line.starts_with(STOPPED_MAP) && !self.stopped.contains(&line) {
            self.stopped.push(line.clone());
        }
        // Only a line that carries a count is the importer's place: "field: wet rules x took 26 s", "field: x is made again" and the like
        // changed the bar's place to the start of the stage (setup-map-count).
        // The walls of the two released maps are written (and counted "1 of 2") near the start of the stage, before any map is made: a walls line
        // is the walls PASS only once the water pass has begun.
        if let Some((area, _, _)) = line.starts_with("field: ").then(|| field_progress(&line)).flatten() {
            if area.starts_with("wet rules ") || area.starts_with("borders ") {
                self.water_seen = true;
            }
            if !area.starts_with("walls ") || self.water_seen {
                self.field = line.clone();
            }
        }
        if line.starts_with("pokemon ") && line.contains('/') {
            self.pokemon = line.clone();
        }
        if line.starts_with("world: step ") {
            self.world_step = line.clone();
        } else if line.starts_with("world: place ") {
            self.world_place = line.clone();
        }
        if line.starts_with("bdsp: variant ") {
            self.bdsp = line.clone();
        } else if is_bdsp_progress(&line) {
            self.bdsp_phase = line.clone();
        }
        self.tail.push_back(line);
        if self.tail.len() > 400 {
            self.tail.pop_front();
        }
    }
    fn progress_text(&self) -> String {
        let mut text = self.stages.join("\n");
        if !self.field.is_empty() {
            text += "\n";
            text += &self.field;
        }
        if !self.pokemon.is_empty() {
            text += "\n";
            text += &self.pokemon;
        }
        for line in [&self.world_step, &self.world_place, &self.bdsp_phase, &self.bdsp] {
            if !line.is_empty() {
                text += "\n";
                text += line;
            }
        }
        text
    }
}

/// How far the scenery importer is: the last "field: <area> (n of N)" line it printed, as (area, n, N).
fn field_progress(output: &str) -> Option<(String, usize, usize)> {
    let last = output.lines().rev().find(|l| l.starts_with("field: "))?;
    let (area, counts) = last["field: ".len()..].rsplit_once(" (")?;
    let (n, total) = counts.strip_suffix(')')?.split_once(" of ")?;
    let (n, total) = (n.trim().parse().ok()?, total.trim().parse().ok()?);
    (total > 0 && !area.is_empty()).then(|| (area.to_string(), n, total))
}

/// The scenery stage runs four counted passes one after the other: the maps (`field: <map> (n of N)`), the borders (`field: borders <map> (n of N)`, the
/// water pass's first step), the water pass (`field: wet rules <map> (n of N)`) and the walls (`field: walls <map> (n of N)`). Each owns a share of the stage's bar, in the order they run, so a pass counting from 1 again moves the
/// bar on and never back. Shares from measured times: the maps about 39 minutes on 8 workers, the water pass about 24 minutes one map at a time; the walls
/// pass follows the water pass and is short (taken as a twentieth of the water pass's time).
// ONE place for the shares (they add up to 1; a test holds it). Seconds of a whole run on 8 workers, read from 1.3.0's own test run: the maps 3420
// (57 minutes up to the last map); the borders 502 on one core (the pass stood silent from second 4423 to 4925), through the pool and with each file
// read and written once about 502 / 8 = 63; the water pass 1440 one map at a time = 1440 / 8 = 180 through the pool; walls about a twentieth of the
// water pass, 72 / 8 = 9; total 3672: 0.931 / 0.017 / 0.049 / 0.003.
const SCENERY_MAPS_SHARE: f32 = 0.931;
const SCENERY_BORDERS_SHARE: f32 = 0.017;
const SCENERY_WATER_SHARE: f32 = 0.049;
const SCENERY_WALLS_SHARE: f32 = 0.003;

#[derive(Debug, Clone, Copy, PartialEq)]
enum SceneryPass {
    Maps,
    Borders,
    Water,
    Walls,
}

/// Where the scenery importer is: the pass, what it works on (in a player's words), and its count `n of of`.
#[derive(Debug, Clone, PartialEq)]
struct SceneryProgress {
    pass: SceneryPass,
    area: String,
    n: usize,
    of: usize,
}

/// A map's id in words: `viridian_forest` -> `Viridian Forest`, `route22` -> `Route 22`, `seafoam_islands_b3f` -> `Seafoam Islands B3F` (a floor code
/// keeps its letters together in capitals; any other word is split from its number).
fn area_words(area: &str) -> String {
    let is_floor = |w: &str| {
        let d = w.strip_prefix('b').unwrap_or(w);
        d.len() >= 2 && d.ends_with('f') && d[..d.len() - 1].chars().all(|c| c.is_ascii_digit())
    };
    area.split('_')
        .filter(|w| !w.is_empty())
        .map(|w| {
            if is_floor(w) {
                return w.to_uppercase();
            }
            let cut = w.find(|c: char| c.is_ascii_digit()).filter(|&i| i > 0);
            let (word, num) = cut.map_or((w, ""), |i| (&w[..i], &w[i..]));
            let mut c = word.chars();
            let head = c.next().map_or(String::new(), |f| f.to_uppercase().collect::<String>() + c.as_str());
            if num.is_empty() { head } else { format!("{head} {num}") }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// The scenery importer's place from its last counted `field:` line, with the pass that line belongs to.
fn scenery_progress(output: &str) -> Option<SceneryProgress> {
    let (area, n, of) = field_progress(output)?;
    let (pass, area) = if let Some(rest) = area.strip_prefix("borders ") {
        (SceneryPass::Borders, rest.to_string())
    } else if let Some(rest) = area.strip_prefix("wet rules ") {
        (SceneryPass::Water, rest.to_string())
    } else if let Some(rest) = area.strip_prefix("walls ") {
        (SceneryPass::Walls, rest.to_string())
    } else {
        (SceneryPass::Maps, area.split(" kept,").next().unwrap_or(&area).to_string())
    };
    Some(SceneryProgress { pass, area: area_words(&area), n, of })
}

impl SceneryProgress {
    /// The scenery stage's own fraction: the passes before this one are done, this one is `n - 1` maps in (the map `n` has begun, not ended).
    fn fraction(&self) -> f32 {
        let (before, share) = match self.pass {
            SceneryPass::Maps => (0.0, SCENERY_MAPS_SHARE),
            SceneryPass::Borders => (SCENERY_MAPS_SHARE, SCENERY_BORDERS_SHARE),
            SceneryPass::Water => (SCENERY_MAPS_SHARE + SCENERY_BORDERS_SHARE, SCENERY_WATER_SHARE),
            SceneryPass::Walls => (SCENERY_MAPS_SHARE + SCENERY_BORDERS_SHARE + SCENERY_WATER_SHARE, SCENERY_WALLS_SHARE),
        };
        before + share * (self.n.min(self.of) as f32 - 1.0).max(0.0) / self.of as f32
    }
    /// What runs, in a player's words.
    fn words(&self) -> String {
        match self.pass {
            SceneryPass::Maps => format!("Scenery: {}, map {} of {}", self.area, self.n, self.of),
            SceneryPass::Borders => format!("Borders: {}, map {} of {}", self.area, self.n, self.of),
            SceneryPass::Water => format!("Water and shores: {}, map {} of {}", self.area, self.n, self.of),
            SceneryPass::Walls => format!("Walls: {}, map {} of {}", self.area, self.n, self.of),
        }
    }
}

/// The no-progress watch of a window-less run. Returns None when the job finishes, and Some((what it was doing, how
/// long nothing changed, true when it was the second limit: the helper printed nothing)) when either limit passes:
/// - `limit`: nothing has changed, not the part texts, the activity, the fraction, nor the pulse (a new line a helper
///   printed, processor time it used, bytes it wrote). A step that keeps working is not ended.
/// - `hard`: no new output line and no change of the part texts, the activity or the fraction, however much the
///   processor or the disk is used. A helper that spins or writes in a loop and says nothing is not working.
pub fn watch(st: &Shared, limit: Duration, hard: Duration, poll: Duration) -> Option<(String, Duration, bool)> {
    let began = std::time::Instant::now();
    watch_clocked(st, limit, hard, || {
        std::thread::sleep(poll);
        began.elapsed()
    })
}

/// `watch` with its clock handed in: `tick` waits for the next look at the job and returns how long the watch has run. The
/// production clock sleeps and reads the wall clock; a test's `tick` moves the job's own state and a clock of its own one step,
/// so what it proves does not depend on how busy the machine is.
pub fn watch_clocked(st: &Shared, limit: Duration, hard: Duration, mut tick: impl FnMut() -> Duration) -> Option<(String, Duration, bool)> {
    let (mut last, mut since) = (String::new(), Duration::ZERO);
    let (mut last_said, mut since_said) = (String::new(), Duration::ZERO);
    loop {
        let at = tick();
        let s = st.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        if s.finished {
            return None;
        }
        let parts = format!("{:?}", s.parts.iter().map(|p| (&p.state, &p.message)).collect::<Vec<_>>());
        let said = format!("{:?} {:?} {} {parts}", s.activity, s.fraction, s.lines);
        let now = format!("{said} {}", s.pulse);
        let doing = || if s.activity.is_empty() { "working".to_string() } else { s.activity.to_lowercase() };
        if now != last {
            (last, since) = (now, at);
        } else if at - since > limit {
            return Some((doing(), at - since, false));
        }
        if said != last_said {
            (last_said, since_said) = (said, at);
        } else if at - since_said > hard {
            return Some((doing(), at - since_said, true));
        }
    }
}

/// Waits (up to `limit`) for the job to finish; true if it did.
pub fn wait_finished(st: &Shared, limit: Duration) -> bool {
    let began = std::time::Instant::now();
    while began.elapsed() < limit {
        if st.lock().unwrap_or_else(std::sync::PoisonError::into_inner).finished {
            return true;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    false
}

/// Hides key material: any run of 16+ hex digits, and any line that names a title key.
pub fn scrub(line: &str) -> String {
    let lower = line.to_ascii_lowercase();
    // hactool echoes keys as `... key "name", (value "...")`; drop such lines entirely.
    if ["titlekey", "title key", "titlekek", "value \""].iter().any(|k| lower.contains(k)) {
        return "[line hidden]".into();
    }
    let mut out = String::with_capacity(line.len());
    let mut run = String::new();
    for c in line.chars().chain(Some(' ')) {
        if c.is_ascii_hexdigit() {
            run.push(c);
            continue;
        }
        out.push_str(if run.len() >= 16 { "[hidden]" } else { &run });
        run.clear();
        out.push(c);
    }
    out.pop();
    out
}

fn python_cmd(work: &Path, script: &str) -> std::process::Command {
    let mut cmd = system::hidden(python(work));
    // The embedded Python ignores PYTHON* variables (its ._pth file makes it isolated), so UTF-8
    // mode and no-bytecode are passed as options. -u: output into a pipe is not held back, so a line a stage prints
    // reaches Setup's watch as it is printed (import_all.py passes -u on to the stages it starts).
    cmd.args(["-u", "-X", "utf8", "-B"]).arg(repo(work).join("rust-prototype").join(script))
        .current_dir(repo(work).join("rust-prototype"))
        .env("PYTHONUTF8", "1")
        .env("PYTHONDONTWRITEBYTECODE", "1")
        // The moves' own sounds (tools/letsgo/moves/wwise.py): made only where the decoder lies.
        .env("FR3D_VGMSTREAM", work.join("importer/vgmstream/vgmstream-cli.exe"));
    cmd
}

/// The folder `to` with `suffix` added to its name, beside it (the same drive: a rename, never a copy).
fn beside(to: &Path, suffix: &str) -> PathBuf {
    let mut name = to.file_name().expect("an assets folder path ends in a name").to_os_string();
    name.push(suffix);
    to.with_file_name(name)
}

/// The size in bytes of every file under `dir`.
fn tree_bytes(dir: &Path) -> std::io::Result<u64> {
    let mut sum = 0;
    for entry in std::fs::read_dir(dir)? {
        let entry = entry?;
        sum += if entry.file_type()?.is_dir() { tree_bytes(&entry.path())? } else { entry.metadata()?.len() };
    }
    Ok(sum)
}

/// A file's own name, for a line the player reads (never the folders around it).
fn file_name(path: &Path) -> std::borrow::Cow<'_, str> {
    path.file_name().map_or_else(|| "a file".into(), |n| n.to_string_lossy())
}

/// `from` copied into `to`, file by file; a copy that fails says WHICH file (the one in `to`) and why.
fn copy_tree(from: &Path, to: &Path, copy_file: &dyn Fn(&Path, &Path) -> std::io::Result<u64>) -> Result<(), String> {
    std::fs::create_dir_all(to).map_err(|e| format!("{}: {e}", to.display()))?;
    for entry in std::fs::read_dir(from).map_err(|e| format!("{}: {e}", from.display()))? {
        let entry = entry.map_err(|e| format!("{}: {e}", from.display()))?;
        let dest = to.join(entry.file_name());
        if entry.file_type().map_err(|e| format!("{}: {e}", entry.path().display()))?.is_dir() {
            copy_tree(&entry.path(), &dest, copy_file)?;
        } else {
            copy_file(&entry.path(), &dest).map_err(|e| format!("{}: {e}", file_name(&dest)))?;
        }
    }
    Ok(())
}

/// The imported folder `from` replaces the game's folder `to` without ever leaving the game with none: the new files are copied BESIDE the old
/// ones (`<to>.new`, the same drive), checked against the size of what was made, and only then swapped in (the old folder is renamed to `<to>.old`,
/// the new one renamed in, the old one deleted last). A copy that fails (the drive is short, a file is locked) deletes the half copy, leaves the
/// old folder exactly as it was and says what failed. A run that stopped between the renames is cleaned up at the next: an `.old` with no `<to>`
/// is put back first. `free` is the free space of the game's drive (None: not known, no check).
fn replace_dir_with(from: &Path, to: &Path, free: Option<u64>, copy_file: &dyn Fn(&Path, &Path) -> std::io::Result<u64>) -> Result<(), String> {
    if !from.is_dir() {
        return Err(format!("expected output missing: {}", from.display()));
    }
    let (new, old) = (beside(to, ".new"), beside(to, ".old"));
    clear_earlier(to, &new, &old)?;
    let need = tree_bytes(from).map_err(|e| format!("Setup couldn't read what it had made ({e}). Run Setup again."))?;
    if let Some(free) = free.filter(|free| *free < need) {
        return Err(format!(
            "Not enough disk space to copy the imported files: they need about {} MB and {} MB are free. Your earlier files are still in place.",
            need.div_ceil(1 << 20),
            free / (1 << 20)
        ));
    }
    let copied = copy_tree(from, &new, copy_file).and_then(|()| match tree_bytes(&new) {
        Ok(got) if got == need => Ok(()),
        Ok(got) => Err(format!("{}: {got} bytes were copied of {need}", new.display())),
        Err(e) => Err(format!("{}: {e}", new.display())),
    });
    if let Err(e) = copied {
        let left = std::fs::remove_dir_all(&new).err().map(|_| " Setup deletes the half copy at the next run.").unwrap_or_default();
        return Err(format!(
            "Copying failed ({e}). Your earlier files are still in place; close programs using the game, check free space and try again.{left}"
        ));
    }
    swap_in(&new, to, &old)
}

fn clear_earlier(to: &Path, new: &Path, old: &Path) -> Result<(), String> {
    if new.exists() {
        std::fs::remove_dir_all(new).map_err(|e| format!("Setup couldn't clear an earlier half copy ({e}). Close any program using the game and try again."))?;
    }
    if old.exists() {
        if to.exists() {
            std::fs::remove_dir_all(old).map_err(|e| format!("Setup couldn't clear an earlier old copy ({e}). Close any program using the game and try again."))?;
        } else {
            std::fs::rename(old, to).map_err(|e| format!("Setup couldn't put your earlier files back ({e}). Close any program using the game and try again."))?;
        }
    }
    Ok(())
}

/// The new files `new` (beside `to`) replace `to`: `to` is renamed to `old`, `new` renamed in, `old` deleted last (see replace_dir_with).
fn swap_in(new: &Path, to: &Path, old: &Path) -> Result<(), String> {
    let had = to.exists();
    if had {
        if let Err(e) = std::fs::rename(to, old) {
            let left = std::fs::remove_dir_all(new).err().map(|_| " Setup deletes the new copy at the next run.").unwrap_or_default();
            return Err(format!("Setup couldn't put the new files in ({e}). Your earlier files are still in place; close programs using the game and try again.{left}"));
        }
    }
    if let Err(e) = std::fs::rename(new, to) {
        let back = if had { std::fs::rename(old, to).err() } else { None };
        return Err(match back {
            None => format!("Setup couldn't put the new files in ({e}). {}try again.", if had { "Your earlier files are still in place; " } else { "" }),
            Some(r) => format!("Setup couldn't put the new files in ({e}) or your earlier ones back ({r}). The next run of Setup puts them back."),
        });
    }
    // The new files are in place: the import worked. The old copy is deleted last and only when there was one (a first install has none to
    // delete). A copy another program still holds is left for the next run, which deletes `<to>.old` before it does anything; it never fails
    // an import whose files are already in the game.
    if had {
        let _ = std::fs::remove_dir_all(old);
    }
    Ok(())
}

/// The made folder `from` goes in place of `to` by RENAME, not by copy (speed review rec 7: the copy of the made files took about 2.5 minutes of an update): the work folder is
/// renamed to `<to>.new` (it works only on one drive, and when no program holds the folder) and swapped in as a copy would be. Returns None when the rename is not possible
/// (another drive, a folder in use, `from` missing): nothing was changed, and the caller copies as before.
fn move_into_place(from: &Path, to: &Path, rename: &dyn Fn(&Path, &Path) -> std::io::Result<()>) -> Option<Result<(), String>> {
    if !from.is_dir() {
        return None;
    }
    let (new, old) = (beside(to, ".new"), beside(to, ".old"));
    if let Err(e) = clear_earlier(to, &new, &old) {
        return Some(Err(e));
    }
    if let Some(parent) = to.parent() {
        let _ = std::fs::create_dir_all(parent);      // a first install has no assets folder yet (the copy makes it too)
    }
    // A folder that cannot be renamed (another drive, in use) is left exactly where it was: the copy takes over.
    rename(from, &new).ok()?;
    Some(swap_in(&new, to, &old))
}

fn replace_dir_using(from: &Path, to: &Path, free: Option<u64>, rename: &dyn Fn(&Path, &Path) -> std::io::Result<()>, copy_file: &dyn Fn(&Path, &Path) -> std::io::Result<u64>) -> Result<(), String> {
    match move_into_place(from, to, rename) {
        Some(done) => done,
        None => replace_dir_with(from, to, free, copy_file),
    }
}

fn replace_dir(from: &Path, to: &Path) -> Result<(), String> {
    replace_dir_using(from, to, system::free_space(to), &|a, b| std::fs::rename(a, b), &|a, b| std::fs::copy(a, b))
}

/// `groups`: the FireRed groups to make (notes::to_make); a group's scripts run and its folder is replaced, the
/// other group's folder is not touched.
fn import_firered(rom: &Rom, dir: &Path, work: &Path, cx: &mut Ctx, groups: &[crate::notes::Recipe]) -> Result<(), String> {
    let repo = repo(work);
    // The importers read the player's file here (BL-2990: inside the project, not the third-party folder).
    let roms = repo.join("rust-prototype/rom");
    std::fs::create_dir_all(&roms).map_err(|e| e.to_string())?;
    let copy = roms.join("firered_usa.gba");
    std::fs::copy(&rom.path, &copy).map_err(|e| file_failure("Your FireRed file", &e))?;
    let stages = crate::notes::stages_of(groups, &FIRERED_STAGES);
    let result = (|| {
        // What each script is to the player while it runs, and when it fails.
        let says = |script: &str| match script {
            "import_battle_art.py" => ("Reading battle sprites from your FireRed game", "Setup couldn't read the battle sprites from your FireRed file."),
            "import_music.py" => ("Recording the music from your FireRed game", "Setup couldn't record the music from your FireRed file."),
            "import_item_icons.py" => ("Reading the item pictures from your FireRed game", "Setup couldn't read the item pictures from your FireRed file."),
            // W-3 (Z1, C1): FireRed's sound effects and fanfares, rendered, and its 388 cries, unpacked, into the
            // music folder's `sound` folder, so the one copy below carries them.
            _ => ("Recording the sounds and cries from your FireRed game", "Setup couldn't record the sounds from your FireRed file."),
        };
        for script in &stages {
            let (doing, failed) = says(script);
            cx.mark(&format!("FireRed: {script} begins"));
            cx.activity(doing, None);
            run_tool(&mut python_cmd(work, &format!("tools/{script}")), cx, false).map_err(|e| if e == CANCELLED { e } else { failed.to_string() })?;
        }
        cx.mark("FireRed: copying what was made into the game's folder");
        let assets = repo.join("rust-prototype/assets");
        let made = |group: &str| groups.iter().any(|g| g.group == group);
        if made("firered_battle") {
            replace_dir(&assets.join("battle"), &dir.join("assets/battle"))?;
        }
        if made("firered_items") {
            replace_dir(&assets.join("items"), &dir.join("assets/items"))?;
        }
        if made("firered_music") {
            replace_dir(&assets.join("music"), &dir.join("assets/music"))?;
            // Music that has just been added plays: the setting is turned on with it, and left alone otherwise.
            system::set_config(dir, "music", "1")?;
        }
        Ok(())
    })();
    let _ = std::fs::remove_file(&copy);
    result
}

fn copy_range(nsp: &Path, offset: u64, size: u64, out: &Path, cx: &Ctx, done: &mut u64, total: u64) -> Result<(), String> {
    let mut src = File::open(nsp).map_err(|e| file_failure("Your Let's Go file", &e))?;
    src.seek(SeekFrom::Start(offset)).map_err(|e| e.to_string())?;
    let mut dst = File::create(out).map_err(|e| cx_err("unpacking Let's Go", &e.to_string()))?;
    let mut left = size;
    let mut buf = vec![0u8; 4 << 20];
    while left > 0 {
        let n = (buf.len() as u64).min(left) as usize;
        src.read_exact(&mut buf[..n]).map_err(|e| {
            if e.kind() == std::io::ErrorKind::UnexpectedEof {
                "Your Let's Go file is incomplete. Copy it from your Switch again.".to_string()
            } else {
                file_failure("Your Let's Go file", &e)
            }
        })?;
        dst.write_all(&buf[..n]).map_err(|e| cx_err("unpacking Let's Go", &e.to_string()))?;
        left -= n as u64;
        *done += n as u64;
        cx.fraction(*done as f32 / total as f32);
        if cx.cancelled() {
            return Err(CANCELLED.into());
        }
    }
    Ok(())
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// Returns the importer's count line for the result, for example "148 of 151 Pokémon added." (empty when the
/// Pokémon were not among what was made).
///
/// `groups`: the Let's Go groups to make (notes::to_make). All of them: the six scripts run in a fresh work folder
/// and their two folders replace the game's, as always. Some of them: the work folder starts as a copy of what the
/// game has now, only those groups' scripts run over it, and the folders they write replace the game's. A script
/// makes the same files either way: the scenery scripts read only the game's files and their own unpacked textures,
/// the rooms read only the room models, the people list the trees and props already there, and the Pokémon read
/// only their own packs.
fn import_letsgo(lg: &LetsGo, dir: &Path, work: &Path, cx: &mut Ctx, groups: &[crate::notes::Recipe], beside: &mut BdBeside, bd: Option<&Bdsp>) -> Result<String, String> {
    let mut added = String::new();
    let mut plan = letsgo_plan(groups);
    let whole = plan.scripts.len() == LETSGO_SCRIPTS.len();
    let skipped = without_replaced_field(&mut plan, dir);
    let scripts = &plan.scripts;
    // (an update whose rows name only maps a made world replaces has nothing left to run)
    if scripts.is_empty() {
        return Ok(added);
    }
    let made = |group: &str| groups.iter().any(|g| g.group == group);
    // The folders the scripts to run write into: the scenery and the rooms into letsgo, the people and the
    // Pokémon into models.
    let (writes_letsgo, writes_models) = (made("letsgo_scenery") || made("letsgo_rooms") || made("letsgo_world"), made("letsgo_people") || made("letsgo_pokemon"));
    // The unpacked files kept by the last run (romfs_cache): reused when they were made from these very files, else unpacked again and kept.
    let cache = crate::romfs_cache::Cache::new(dir);
    let sources: Vec<&Path> = std::iter::once(lg.game.path.as_path()).chain(lg.update.as_ref().map(|u| u.path.as_path())).collect();
    let fingerprint = crate::romfs_cache::fingerprint(&sources).ok();
    let kept = fingerprint.as_deref().and_then(|f| cache.lookup(f));
    // With the unpacked game already there, the program copies and a second unpacked game are not asked for.
    let need = letsgo_peak(letsgo_program(lg), kept.is_some());
    // The reading of Brilliant Diamond's files beside this import needs its own room as well: both are asked for at once, and short of both it is not
    // started (no new refusal: the part reads after, with its own check, as it always did).
    if system::free_space(work).is_some_and(|free| free < need + BDSP_READ_IN_PLACE) {
        beside.end();
    }
    if system::free_space(work).is_some_and(|free| free < need) {
        return Err(letsgo_space_message(kept.is_some(), need));
    }
    let lgdir = work.join("letsgo");
    // hactool turns the paths it is given into UTF-16 assuming UTF-8, but Windows hands it the
    // local code page, so any folder with a letter outside English broke it ("Failed to convert
    // ... to UTF-16"). It runs inside lgdir and only ever sees these short relative paths.
    let switch = lgdir.join(".switch");
    std::fs::create_dir_all(&switch).map_err(|e| e.to_string())?;
    let base_nca = lgdir.join("game.nca");
    let update_nca = lgdir.join("update.nca");
    let work_romfs = lgdir.join("romfs");
    let result = (|| {
      let romfs = if let Some(kept) = kept {
        cx.mark("Let's Go: unpacked files kept from the last run are the same: reused");
        kept
      } else {
        cx.mark("Let's Go: copying the game's program out of your files");
        cx.activity("Opening your Let's Go game", Some(0.));
        let total = lg.game.program.size + lg.update.as_ref().map_or(0, |u| u.program.size);
        let mut done = 0;
        copy_range(&lg.game.path, lg.game.program.offset, lg.game.program.size, &base_nca, cx, &mut done, total)?;
        if let Some(u) = &lg.update {
            copy_range(&u.path, u.program.offset, u.program.size, &update_nca, cx, &mut done, total)?;
        }
        // hactool reads title keys only from $HOME/.switch/title.keys, and HOME is lgdir; this
        // private copy is deleted below, with the copy of the keys file.
        let mut keys = format!("{} = {}\n", hex(&lg.game.rights_id), hex(&lg.game.title_key));
        if let Some(u) = &lg.update {
            keys += &format!("{} = {}\n", hex(&u.rights_id), hex(&u.title_key));
        }
        std::fs::write(switch.join("title.keys"), keys).map_err(|e| e.to_string())?;

        cx.mark("Let's Go: unpacking begins");
        cx.activity("Unpacking Let's Go (with its models, half an hour or more)", Some(0.0));
        // The unpacked game is about the size of the program files copied out of the NSPs, so
        // progress is the data written so far against that (held just below 100% until done).
        let expected = lg.game.program.size.max(1);
        std::fs::copy(&lg.keys.path, switch.join("prod.keys"))
            .map_err(|e| file_failure("Your keys file", &e))?;
        let mut cmd = system::hidden(work.join("importer/hactool/hactool.exe"));
        cmd.args(["-k", ".switch/prod.keys", "-t", "nca", "--romfsdir=romfs"]).env("HOME", ".").env("USERPROFILE", ".");
        if lg.update.is_some() {
            cmd.args(["--basenca=game.nca", "update.nca"]);
        } else {
            cmd.arg("game.nca");
        }
        cmd.current_dir(&lgdir);
        let unpacked = run_tool_with(&mut cmd, cx, true, |cx, _: &str| {
            let written = system::folder_size(&work_romfs);
            cx.fraction((written as f32 / expected as f32).min(0.99));
        });
        let _ = std::fs::remove_dir_all(&switch);
        let _ = std::fs::remove_file(&base_nca);
        let _ = std::fs::remove_file(&update_nca);
        if unpacked.as_ref().is_err_and(|e| e == CANCELLED) {
            return Err(CANCELLED.into());
        }
        if unpacked.is_err() || !work_romfs.join("bin/archive").is_dir() {
            return Err("Setup couldn't open your Let's Go game. Check that the keys file comes from a Switch whose system version is at least as new as the game and its update, and that the game files are complete.".into());
        }
        // Kept for the next run (about 6 GB in the install's .setup-cache); when it cannot be kept (a full drive) this run goes on with what it unpacked.
        match fingerprint.as_deref().map(|f| cache.store(f, &work_romfs)) {
            Some(Ok(path)) => path,
            _ => work_romfs.clone(),
        }
      };

        cx.mark("Let's Go: unpacked");
        let assets = repo(work).join("rust-prototype/assets");
        // D-1426: what a stopped run of this Setup made from these files for this choice is taken up; its scenery takes the place of the game's.
        let records = writes_letsgo || writes_models || made("letsgo_effects") || made("letsgo_items");
        let made_stamp = fingerprint.as_deref().filter(|_| records).map(|f| crate::goes_on::stamp(f, scripts, plan.field_maps.as_deref(), plan.rooms.as_deref()));
        let went_on = made_stamp.as_deref().is_some_and(|s| crate::goes_on::has_scenery(dir, s));
        let clear_scenery = clears_whole_scenery(made("letsgo_scenery"), plan.field_maps.as_deref(), &plan.scripts);
        let clear_rooms = made("letsgo_rooms") && plan.rooms.is_none();
        let bring = |folder: &str| -> Result<(), String> {
            let have = dir.join("assets").join(folder);
            // Only the folders the scripts write, and the kit the people's script reads, where the scripts say which.
            if let (true, Some(parts)) = (folder == "letsgo", letsgo_parts(scripts)) {
                std::fs::create_dir_all(assets.join(folder)).map_err(|e| cx_err("reading what the game already has", &e.to_string()))?;
                for part in parts_to_read(&parts, made("letsgo_people"), clear_rooms).into_iter().filter(|p| have.join(p).is_dir()) {
                    system::copy_dir(&have.join(part), &assets.join(folder).join(part)).map_err(|e| cx_err("reading what the game already has", &e.to_string()))?;
                }
                return Ok(());
            }
            if have.is_dir() {
                // What is emptied just below is not copied first: a whole remake copied all the scenery to delete it (46 s of an update).
                let (scenery, rooms) = if folder == "letsgo" { (clear_scenery, clear_rooms) } else { (false, false) };
                let copied = if folder == "letsgo" && !writes_letsgo {
                    copy_kit_alone(&have, &assets.join(folder))
                } else if scenery || rooms {
                    copy_what_stays(&have, &assets.join(folder), scenery, rooms)
                } else {
                    system::copy_dir(&have, &assets.join(folder)).map(|_| ())
                };
                copied.map_err(|e| cx_err("reading what the game already has", &e.to_string()))?;
            }
            Ok(())
        };
        let clear = || clear_made(&assets.join("letsgo"), clear_scenery, clear_rooms).map_err(|e| cx_err("reading what the game already has", &e.to_string()));
        if !whole {
            // Some of the groups: the scripts run over a copy of what the game has now. The scenery's folder when
            // something in it is made or read (the people's script lists the trees and props in it); the models'
            // folder when one of its two groups is made and the other kept.
            cx.mark("Let's Go: copying what the game has now, for the scripts to run over");
            cx.activity("Reading what the game already has", None);
            for (folder, needed) in [("letsgo", writes_letsgo || made("letsgo_people")), ("models", made("letsgo_people") != made("letsgo_pokemon"))] {
                if needed && !(went_on && folder == "letsgo") {
                    bring(folder)?;
                }
            }
            // What a group makes starts empty, as in a whole import: a piece its new recipe no longer makes must
            // not stay behind from the old one.
            // The scenery made for some maps only keeps every other map's files: the field importer clears the files of the maps it makes.
            // The rooms made for some rooms only keep every other room's: the rooms importer clears the files of the rooms it makes (D-1108).
            if !went_on {
                clear()?;
            }
        }
        // The people and the Pokémon both made (a whole import among them): the models' work copy starts without the game's folder, and
        // what is made replaces that folder whole. Brilliant Diamond's models live in it too, and no Let's Go script makes them, so the
        // copy starts with them (#823: made without the Brilliant Diamond files, they were lost and Setup asked for the files again).
        if made("letsgo_people") && made("letsgo_pokemon") {
            keep_bdsp_models(&dir.join("assets/models"), &assets.join("models")).map_err(|e| cx_err("reading what the game already has", &e))?;
        }
        let total = scripts.len();
        let first = STAGES.iter().find(|(script, _)| Some(script) == scripts.first()).map_or("", |(_, name)| name);
        cx.mark(&format!("Let's Go: making {}", scripts.join(", ")));
        cx.activity(&format!("Building Let's Go models: {first} (1 of {total})"), Some(0.0));
        if let Some(s) = &made_stamp {
            // Over the copies of what the game has, so the pieces made since are the ones the scripts find.
            let mut copy_scenery = || {
                if !whole && (writes_letsgo || made("letsgo_people")) {
                    bring("letsgo")?;
                    clear()?;
                }
                Ok(())
            };
            if take_up(dir, s, &assets, went_on, &mut copy_scenery)? {
                cx.mark("Let's Go: going on from what the stopped run made");
            }
            crate::goes_on::begin(work, dir, s);
        }
        let mut cmd = letsgo_import_cmd(work, &romfs, scripts, whole && !skipped, &plan);
        if beside.live() {
            cmd.env("FR3D_IMPORT_CLAIMS", claims_dir(work));
        } else {
            cmd.env_remove("FR3D_IMPORT_CLAIMS");
        }
        cmd.env_remove("FR3D_IMPORT_BESIDE");
        upper_rooms_only(&mut cmd, world_made(&plan.scripts, dir));
        world_areas(&mut cmd, groups);
        bd_for_world(&mut cmd, bd.map(|bd| (bd.game.path.as_path(), bd.update.as_ref().map(|u| u.path.as_path()), bd.keys.path.as_path())), scripts);
        // import_all.py prints "== <script>" as it starts each of its stages.
        // The bar of this step only grows (setup-map-count): a line without a count, or a pass that counts from 1 again, never moves it back.
        let mut high = 0.0f32;
        let output = run_tool_beside(&mut cmd, cx, false, |cx, seen: &str| {
            if let Some((i, name)) = letsgo_stage(seen, scripts) {
                // The Pokémon stage is the long one: it prints "pokemon <n>/<total> ..." per kind. The scenery stage
                // prints "field: <area> (n of N)" per map, then the same for its water and walls passes.
                let world = world_progress(seen).filter(|_| name == WORLD_STAGE);
                let (text, fraction) = match (pokemon_progress(seen).filter(|_| name == POKEMON_STAGE), scenery_progress(seen).filter(|_| name == FIELD_STAGE)) {
                    (Some((n, of)), _) => (
                        format!("Building Let's Go models: Pokémon {n} of {of} ({i} of {total})"),
                        (i as f32 - 1.0 + n as f32 / of as f32) / total as f32,
                    ),
                    (None, Some(p)) => (format!("Building Let's Go models: {} ({i} of {total})", p.words()), (i as f32 - 1.0 + p.fraction()) / total as f32),
                    (None, None) => match world {
                        Some((done, words)) => (format!("Building Let's Go models: {name}, {words} ({i} of {total})"), (i as f32 - 1.0 + done) / total as f32),
                        None => (format!("Building Let's Go models: {name} ({i} of {total})"), (i - 1) as f32 / total as f32),
                    },
                };
                high = high.max(fraction);
                cx.activity(&text, Some(high));
            }
        }, beside)
        .map_err(|e| {
            if e == CANCELLED {
                return e;
            }
            // What the next run goes on from: nothing of this part but the unpacked game, when it is kept.
            let again = if fingerprint.as_deref().and_then(|f| cache.lookup(f)).is_some() { " The next run goes on, without unpacking." } else { "" };
            format!("{}{again}", letsgo_stop_message(cx.stop.as_ref(), scripts))
        })?;
        // The count is the importer's last line, so it is read once the importer has ended.
        added = pokemon_count(&output);
        crate::goes_on::strip(work);
        cx.mark("Let's Go: copying what was made into the game's folder");
        if writes_letsgo {
            put_letsgo(&assets.join("letsgo"), &dir.join("assets/letsgo"), letsgo_parts(scripts).filter(|_| !whole).as_deref())?;
        }
        if writes_models {
            replace_dir(&assets.join("models"), &dir.join("assets/models"))?;
        }
        // The move effects' pictures and models: their own folder, read from the RomFS alone.
        if made("letsgo_effects") {
            // Brilliant Diamond's moves live in the same folder and no Let's Go script makes them.
            keep_bdsp_moves(&dir.join("assets/letsgo_effects"), &assets.join("letsgo_effects")).map_err(|e| cx_err("reading what the game already has", &e))?;
            replace_dir(&assets.join("letsgo_effects"), &dir.join("assets/letsgo_effects"))?;
        }
        // The item pictures (D-592): their own folder, read from the RomFS alone (with the view the game draws the balls in).
        if made("letsgo_items") {
            replace_dir(&assets.join("letsgo_items"), &dir.join("assets/letsgo_items"))?;
        }
        crate::goes_on::end(work, dir);
        Ok(())
    })();
    let _ = std::fs::remove_dir_all(&lgdir);
    result.map(|()| added)
}

/// The folders of `assets/letsgo` that the scripts write, when none of them writes beside them (the field and spawns scripts write at its
/// top, among the scenery's files); None then, and the whole folder is copied there and back.
fn letsgo_parts(scripts: &[&str]) -> Option<Vec<&'static str>> {
    let mut parts = Vec::new();
    for script in scripts {
        match *script {
            "import_letsgo_kit.py" => parts.push("kit"),
            "import_letsgo_rooms.py" => parts.push("rooms"),
            "import_letsgo_battle.py" => parts.push("battle"),
            "import_letsgo_world.py" => parts.push("world"),
            // (these write outside `assets/letsgo`)
            "import_letsgo_trainers.py" | "import_letsgo_pokemon.py" | "import_letsgo_effects.py" | "import_letsgo_items.py" => {}
            _ => return None,
        }
    }
    Some(parts)
}

/// The folders of the game's `assets/letsgo` the work copy starts with when only `parts` are written: those, and the kit the people's script reads;
/// not the rooms when they are all made anew.
fn parts_to_read(parts: &[&'static str], people: bool, clear_rooms: bool) -> Vec<&'static str> {
    let kit = (people && !parts.contains(&"kit")).then_some("kit");
    parts.iter().copied().chain(kit).filter(|p| !(*p == "rooms" && clear_rooms)).collect()
}

/// With a world made (by this run, or standing whole in the game) the old field maps are not made: the game reads a made zone in their place.
/// -> whether the field script was taken out of the plan.
fn without_replaced_field(plan: &mut LetsGoPlan, dir: &Path) -> bool {
    let world = world_made(&plan.scripts, dir);
    if !world || !plan.scripts.contains(&LETSGO_SCRIPTS[0]) {
        return false;
    }
    plan.scripts.retain(|s| *s != LETSGO_SCRIPTS[0]);
    (plan.field_maps, plan.keyed_maps) = (None, None);
    true
}

/// Whether the game will have a made world: this run makes it, or one stands whole.
fn world_made(scripts: &[&str], dir: &Path) -> bool {
    scripts.contains(&WORLD_SCRIPT) || dir.join("assets/letsgo/world/whole").is_file()
}

/// Tells the rooms importer which rooms the game will read.
/// With a made world it builds them for the Pokemon Centers' upper floors alone, which the world lays nothing on.
fn upper_rooms_only(cmd: &mut std::process::Command, world: bool) {
    if world {
        cmd.env("FR3D_LETSGO_UPPER_ROOMS", "1");
    } else {
        cmd.env_remove("FR3D_LETSGO_UPPER_ROOMS");      // a variable the player's own environment holds must not narrow the rooms
    }
}

/// The finished work copy put into the game: each written folder alone where the scripts say which, else the whole of `letsgo`.
fn put_letsgo(made: &Path, game: &Path, parts: Option<&[&str]>) -> Result<(), String> {
    match parts {
        Some(parts) => parts.iter().try_for_each(|p| replace_dir(&made.join(p), &game.join(p))),
        None => replace_dir(made, game),
    }
}

/// Whether the work copy's whole scenery is emptied before the scripts run: when the scenery is made and no map list says it is made for
/// some maps only (the field importer clears the files of the maps it makes itself).
/// setup-remake-named: and the field script runs: a scenery made only for a stage a row names (battle, kit, spawns) empties nothing of the maps.
fn clears_whole_scenery(scenery_made: bool, field_maps: Option<&str>, scripts: &[&str]) -> bool {
    scenery_made && field_maps.is_none() && scripts.contains(&LETSGO_SCRIPTS[0])
}

/// Whether the entry `name` of `assets/letsgo` belongs to a group made anew: the rooms own `rooms`, the scenery everything else but `world`,
/// which its own stage makes again (and takes up from its records).
fn made_anew(name: &std::ffi::OsStr, scenery: bool, rooms: bool) -> bool {
    if name == "world" { false } else if name == "rooms" { rooms } else { scenery }
}

/// The people alone are made (no scenery, no rooms): their script reads the kit's pieces from `assets/letsgo` and nothing else there, and nothing of
/// that folder goes back into the game, so the kit alone is copied, not gigabytes of maps and rooms.
fn copy_kit_alone(from: &Path, to: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(to)?;
    let kit = from.join("kit");
    if kit.is_dir() {
        system::copy_dir(&kit, &to.join("kit"))?;
    }
    Ok(())
}

/// The copy of the game's `assets/letsgo` the scripts run over, without what `clear_made` would empty again.
fn copy_what_stays(from: &Path, to: &Path, scenery: bool, rooms: bool) -> std::io::Result<()> {
    std::fs::create_dir_all(to)?;
    for entry in std::fs::read_dir(from)? {
        let entry = entry?;
        if made_anew(&entry.file_name(), scenery, rooms) {
            continue;
        }
        let dest = to.join(entry.file_name());
        if entry.file_type()?.is_dir() {
            system::copy_dir(&entry.path(), &dest)?;
        } else {
            std::fs::copy(entry.path(), &dest)?;
        }
    }
    Ok(())
}

/// Empties, in the work copy of the game's `assets/letsgo`, what the groups about to be made own: the rooms own the
/// `rooms` folder, the scenery everything else in it. (The people and the Pokémon share `assets/models` and its list
/// by key; their scripts replace each model they make.)
fn clear_made(letsgo: &Path, scenery: bool, rooms: bool) -> std::io::Result<()> {
    let Ok(entries) = std::fs::read_dir(letsgo) else { return Ok(()) };
    for entry in entries.flatten() {
        if made_anew(&entry.file_name(), scenery, rooms) {
            let path = entry.path();
            if path.is_dir() { std::fs::remove_dir_all(&path)? } else { std::fs::remove_file(&path)? }
        }
    }
    Ok(())
}

/// Puts Brilliant Diamond's models from the game's models folder (`game`) into the work copy the Let's Go scripts run over (`work`): every
/// entry of the game's `slice-models.json` whose `source` is "bdsp" (the kinds 152 to 386 and the seven balls), with the folders its files are
/// in (`models/bd0152/`, `models/ball_safari/`). The entries go after the work list's own, replacing any of the same key, as the Brilliant
/// Diamond import merges them (bdsp_stages.merge_manifest); the scripts then add Let's Go's beside them, by key. Returns how many were kept: none
/// when the game has no models list or no Brilliant Diamond entry in it.
fn keep_bdsp_models(game: &Path, work: &Path) -> Result<usize, String> {
    // A stopped Brilliant Diamond import's kinds are not in the list yet: its records say which they are.
    crate::goes_on::carry_bd(game, work);
    let read = |path: &Path| -> Option<Vec<serde_json::Value>> { serde_json::from_str(&std::fs::read_to_string(path).ok()?).ok() };
    let bd: Vec<serde_json::Value> = read(&game.join("slice-models.json")).unwrap_or_default().into_iter().filter(|e| e["source"] == "bdsp").collect();
    if bd.is_empty() {
        return Ok(0);
    }
    let folders: std::collections::BTreeSet<&str> = bd
        .iter()
        .flat_map(|e| ["file", "shiny_file", "female_file", "female_shiny_file"].map(|field| e[field].as_str()))
        .flatten()
        .filter_map(|file| file.strip_prefix("models/")?.rsplit_once('/').map(|(folder, _)| folder))
        .filter(|folder| !folder.split('/').any(|part| part.is_empty() || part == ".." || part == "."))
        .collect();
    for folder in folders {
        let from = game.join(folder);
        if from.is_dir() {
            system::copy_dir(&from, &work.join(folder)).map_err(|e| format!("{}: {e}", from.display()))?;
        }
    }
    let path = work.join("slice-models.json");
    let keys: std::collections::HashSet<&str> = bd.iter().filter_map(|e| e["key"].as_str()).collect();
    let mut list = read(&path).unwrap_or_default();
    list.retain(|e| !e["key"].as_str().is_some_and(|k| keys.contains(k)));
    let kept = bd.len();
    list.extend(bd);
    std::fs::create_dir_all(work).and_then(|()| std::fs::write(&path, serde_json::to_string_pretty(&list).unwrap_or_default())).map_err(|e| format!("{}: {e}", path.display()))?;
    Ok(kept)
}

/// Copies the moves Brilliant Diamond made (made/<n>.json that name it, with its `bd-` pictures, models and sounds) from the game's effects folder
/// `old` into the work copy `new` that replaces it. Returns how many moves were kept.
fn keep_bdsp_moves(old: &Path, new: &Path) -> Result<usize, String> {
    let copy = |from: &Path, rel: &Path| -> Result<(), String> {
        let to = new.join(rel);
        std::fs::create_dir_all(to.parent().unwrap_or(new)).and_then(|()| std::fs::copy(from, &to)).map(|_| ()).map_err(|e| format!("{}: {e}", from.display()))
    };
    let entries = |folder: &str| std::fs::read_dir(old.join(folder)).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.is_file()).collect::<Vec<_>>();
    let mut kept = 0;
    for path in entries("made") {
        let Some(name) = path.file_name() else { continue };
        let by_bd = std::fs::read_to_string(&path).ok().and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok()).is_some_and(|v| v["move"]["game"] == "bdsp");
        if by_bd && !new.join("made").join(name).exists() {
            copy(&path, &Path::new("made").join(name))?;
            kept += 1;
        }
    }
    for folder in ["made/pictures", "made/models", "made/sounds"] {
        for path in entries(folder) {
            let Some(name) = path.file_name().filter(|n| n.to_string_lossy().starts_with("bd-")) else { continue };
            copy(&path, &Path::new(folder).join(name))?;
        }
    }
    Ok(kept)
}

/// The importer's count from its finished output: its last "pokemon: <n> of <m> Pokemon added ..." line, in plain
/// words; empty when it printed none. The importer prints other "pokemon: ..." lines after the count (its fine-tune
/// rows): 0.10.1's Setup took the last of those for the count and ended its Let's Go part with "... are ready.
/// fine-tune rows {'eye_pair_step': 1} (table 860144a21521)."
fn pokemon_count(output: &[String]) -> String {
    output.iter().rev().find(|l| l.starts_with("pokemon: ") && l.contains(" Pokemon added")).map_or_else(String::new, |l| pokemon_added(l))
}

/// The importer's last line, "pokemon: 148 of 151 Pokemon added (not added: mr_mime, ditto); ...",
/// in plain words for the result: "148 of 151 Pokémon added. Not added: Mr Mime, Ditto."
fn pokemon_added(line: &str) -> String {
    let body = line.trim_start_matches("pokemon: ").split(';').next().unwrap_or("").trim();
    let (count, missing) = match body.split_once(" (not added: ") {
        Some((count, rest)) => (count, rest.trim_end_matches(')')),
        None => (body, ""),
    };
    let mut out = format!("{}.", count.replace("Pokemon", "Pokémon"));
    if !missing.is_empty() {
        // Each word capitalised by its first character, never by byte (BL-2949: an empty word, from "a__b"
        // or a trailing "_", or a first letter of more than one byte, panicked here).
        let capital = |w: &str| {
            let mut c = w.chars();
            c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default()
        };
        let names: Vec<String> = missing
            .split(", ")
            .map(|k| k.split('_').filter(|w| !w.is_empty()).map(capital).collect::<Vec<_>>().join(" "))
            .filter(|n| !n.is_empty())
            .collect();
        out += &format!(" Not added: {}.", names.join(", "));
    }
    out
}

/// What the Brilliant Diamond stage's bar says and how far it is, from the importer's lines: a quarter once its game files are open (read in place
/// or unpacked), then up to 95% as "bdsp: variant <n>/<total> <key>: ..." lines come, and 95% for the balls. None before any of its lines.
fn bdsp_bar(output: &str) -> Option<(String, f32)> {
    let building = "Building Brilliant Diamond's Pokémon";
    let variant = output.lines().rev().find(|l| l.starts_with("bdsp: variant ")).and_then(|l| {
        let (n, rest) = l["bdsp: variant ".len()..].split_once('/')?;
        let (n, total): (usize, usize) = (n.parse().ok()?, rest.split(' ').next()?.parse().ok()?);
        (total > 0).then_some((n.min(total), total))
    });
    let phase = output.lines().rev().find(|l| l.starts_with("bdsp: balls") || l.starts_with("bdsp: game files "));
    match (variant, phase) {
        (_, Some(l)) if l.starts_with("bdsp: balls") => Some((format!("{building}: the balls"), 0.95)),
        (Some((n, total)), _) => Some((format!("{building}: {n} of {total}"), 0.25 + 0.7 * n as f32 / total as f32)),
        (None, Some(_)) => Some((building.to_string(), 0.25)),
        (None, None) => None,
    }
}

/// How far the world stage is, of its own part of the bar, and the words for it: the making of the places (step 4, by far the longest) counted
/// by place, every other step by its name. Making is nearly the whole stage, so it fills the bar to 95% and the dressing the rest.
fn world_progress(output: &str) -> Option<(f32, String)> {
    let step = output.lines().rev().find_map(|l| l.strip_prefix("world: step "))?;
    let (number, words) = step.split_once(": ")?;
    let k: u32 = number.split(' ').next()?.parse().ok()?;
    let place = output.lines().rev().find_map(|l| l.strip_prefix("world: place ")).and_then(|l| l.split_once(" of "));
    let counts = place.and_then(|(n, of)| Some((n.parse::<u32>().ok()?, of.trim().parse::<u32>().ok()?))).filter(|(_, of)| *of > 0);
    Some(match (k, counts) {
        (4, Some((n, of))) => (0.95 * n as f32 / of as f32, format!("place {n} of {of}")),
        (5.., _) => (0.95, words.to_string()),
        _ => (0.0, words.to_string()),
    })
}

/// How far the Pokémon importer is: the last "pokemon <n>/<total> <key>: ..." line it printed.
fn pokemon_progress(output: &str) -> Option<(usize, usize)> {
    let last = output.lines().rev().find(|l| l.starts_with("pokemon ") && l.contains('/'))?;
    let (n, rest) = last["pokemon ".len()..].split_once('/')?;
    let total = rest.split(' ').next()?;
    let (n, total) = (n.parse().ok()?, total.parse().ok()?);
    (total > 0).then_some((n, total))
}

/// The Let's Go import's stages in import_all.py's order: the Pokémon, then the move effects (its own folder).
const STAGES: [(&str, &str); 10] = [
    ("import_letsgo_field.py", "scenery"),
    ("import_letsgo_kit.py", "trees, fences and props"),
    ("import_letsgo_rooms.py", "rooms"),
    ("import_letsgo_battle.py", "battle arenas"),
    ("import_letsgo_spawns.py", "wild Pokémon spawn numbers"),
    ("import_letsgo_trainers.py", "people"),
    ("import_letsgo_pokemon.py", "Pokémon"),
    ("import_letsgo_effects.py", "move effects and sounds"),
    ("import_letsgo_items.py", "item pictures"),
    ("import_letsgo_world.py", "the world"),
];

const WORLD_SCRIPT: &str = "import_letsgo_world.py";

/// Brilliant Diamond's game file, its update and the keys file, as the player gave them.
type BdFiles<'a> = (&'a Path, Option<&'a Path>, &'a Path);

/// The world stage dresses the added places from the player's Brilliant Diamond: it is handed the files by name in the environment and reads them
/// where they are (only the rooms it asks for), since Setup's Brilliant Diamond part runs after and keeps nothing unpacked. A variable of the
/// player's own environment hands it nothing.
fn bd_for_world(cmd: &mut std::process::Command, bd: Option<BdFiles>, scripts: &[&str]) {
    for name in ["FR3D_BD_GAME", "FR3D_BD_UPDATE", "FR3D_BD_KEYS"] {
        cmd.env_remove(name);
    }
    let Some((game, update, keys)) = bd.filter(|_| scripts.contains(&WORLD_SCRIPT)) else { return };
    cmd.env("FR3D_BD_GAME", game).env("FR3D_BD_KEYS", keys);
    if let Some(update) = update {
        cmd.env("FR3D_BD_UPDATE", update);
    }
}

/// The places an update's world rows name (`areas`, zone names): the stage forgets their records and makes them again. A row that says "all" names
/// none: the stage then makes what differs from what it made before.
fn world_areas(cmd: &mut std::process::Command, groups: &[crate::notes::Recipe]) {
    cmd.env_remove("FR3D_LETSGO_WORLD_AREAS");
    let Some(world) = groups.iter().find(|g| g.group == "letsgo_world") else { return };
    match &world.areas {
        Some(areas) if !areas.is_empty() => {
            cmd.env("FR3D_LETSGO_WORLD_AREAS", areas.join(","));
        }
        Some(_) => {}
        // No list: the whole world. The stage keeps a record of every place it made, so it is told to drop them all, once for these rows (a
        // stopped run of the same rows keeps what it has made).
        None => {
            use std::hash::{Hash, Hasher};
            let mut rows = std::collections::hash_map::DefaultHasher::new();
            world.rows.iter().for_each(|r| r.id.hash(&mut rows));
            cmd.env("FR3D_LETSGO_WORLD_AREAS", format!("all:{:016x}", rows.finish()));
        }
    }
}

/// A whole world made without Brilliant Diamond's files (no `dressed` mark) is made again once the player has added them: its records leave
/// every place that did not change.
fn with_undressed_world_of(table: &[crate::notes::Recipe], dir: &Path, mut groups: Vec<crate::notes::Recipe>, has_bd: bool) -> Vec<crate::notes::Recipe> {
    let world = dir.join("assets/letsgo/world");
    if has_bd && world.join("whole").is_file() && !world.join("dressed").is_file() && !groups.iter().any(|g| g.group == "letsgo_world") {
        groups.extend(table.iter().find(|r| r.group == "letsgo_world").cloned().map(|mut r| {
            r.areas = Some(Vec::new());      // nothing changed in the places: only their dress is added
            r
        }));
    }
    groups
}

/// The command that runs the importer's scripts over the unpacked game.
fn letsgo_import_cmd(work: &Path, romfs: &Path, scripts: &[&str], whole: bool, plan: &LetsGoPlan) -> std::process::Command {
    let mut cmd = python_cmd(work, "tools/letsgo/import_all.py");
    cmd.arg(romfs);
    cmd.env("FR3D_LETSGO_GOES_ON", "1");      // the importer records what is whole and takes it up (goes_on.py)
    if !whole {
        cmd.arg("--only").arg(scripts.join(","));
    }
    // Set for an update's areas and for nothing else: a variable the player's own environment holds must not narrow a whole run.
    match plan.field_maps.as_deref() {
        Some(maps) => cmd.env("FR3D_LETSGO_FIELD_MAPS", maps),
        None => cmd.env_remove("FR3D_LETSGO_FIELD_MAPS"),
    };
    match plan.keyed_maps.as_deref() {
        Some(maps) => cmd.env("FR3D_LETSGO_KEYED_MAPS", maps),
        None => cmd.env_remove("FR3D_LETSGO_KEYED_MAPS"),
    };
    // The rooms the same way (D-1108): the rooms importer makes these over the rooms the game has and keeps every other room as it is.
    match plan.rooms.as_deref() {
        Some(rooms) => cmd.env("FR3D_LETSGO_ROOMS", rooms),
        None => cmd.env_remove("FR3D_LETSGO_ROOMS"),
    };
    cmd
}

/// What an update makes: the scripts to run and the areas the two groups that can be made for some of their areas are made for.
#[derive(Debug, PartialEq)]
struct LetsGoPlan {
    scripts: Vec<&'static str>,
    /// The scenery made for some maps only (`FR3D_LETSGO_FIELD_MAPS`, comma between).
    field_maps: Option<String>,
    /// The rooms made for some rooms only (`FR3D_LETSGO_ROOMS`, rooms.json's room names, comma between), D-1108.
    rooms: Option<String>,
    /// Of `field_maps`, the maps named only by keyed rows (`FR3D_LETSGO_KEYED_MAPS`): the importer skips one whose key stands (SETUP-MAP-CACHE).
    keyed_maps: Option<String>,
}

/// The scripts to run for these groups and, when the scenery is made for some maps only (`Recipe::areas`), the maps the field importer
/// is told to make (`FR3D_LETSGO_FIELD_MAPS`, comma between): then only its field script runs of the scenery's four, and every other
/// map, the kit, the battle arenas and the spawns stay as the game has them. When the rooms are made for some rooms only, the rooms
/// importer is told which (`FR3D_LETSGO_ROOMS`): every other room stays as the game has it (D-1108).
fn letsgo_plan(groups: &[crate::notes::Recipe]) -> LetsGoPlan {
    let scripts = crate::notes::stages_of(groups, &LETSGO_SCRIPTS);
    let areas = |group: &str| groups.iter().find(|g| g.group == group).and_then(|g| g.areas.as_ref()).map(|a| a.join(","));
    let rooms = areas("letsgo_rooms");
    let Some(named) = groups.iter().find(|g| g.group == "letsgo_scenery").and_then(|g| g.areas.as_ref()) else { return LetsGoPlan { scripts, field_maps: None, rooms, keyed_maps: None } };
    // setup-remake-named: a stage a row names (kit, battle, spawns) is made whole and its script runs; the maps it names are made by area; the field script runs only when a map is named.
    let stage_script = |a: &str| match a {
        "kit" => Some(LETSGO_SCRIPTS[1]),
        "battle" => Some(LETSGO_SCRIPTS[3]),
        "spawns" => Some(LETSGO_SCRIPTS[4]),
        _ => None,
    };
    let maps: Vec<&String> = named.iter().filter(|a| stage_script(a).is_none()).collect();
    let stages: Vec<&str> = named.iter().filter_map(|a| stage_script(a)).collect();
    let scenery = &groups.iter().find(|g| g.group == "letsgo_scenery").expect("found above").stages;
    let scripts = scripts.into_iter().filter(|s| if *s == LETSGO_SCRIPTS[0] { !maps.is_empty() } else { !scenery.iter().any(|x| x == s) || stages.contains(s) }).collect();
    // The maps named only by keyed rows (SETUP-MAP-CACHE): those of the maps made by area; a stage name is never a map.
    let keyed_all = &groups.iter().find(|g| g.group == "letsgo_scenery").expect("found above").keyed_areas;
    let keyed = maps.iter().filter(|m| keyed_all.contains(**m)).map(|m| m.as_str()).collect::<Vec<_>>().join(",");
    LetsGoPlan { scripts, field_maps: (!maps.is_empty()).then(|| maps.iter().map(|m| m.as_str()).collect::<Vec<_>>().join(",")), rooms, keyed_maps: Some(keyed).filter(|k| !k.is_empty()) }
}

/// The scripts alone, in that order (recipes.json names each group's).
pub const LETSGO_SCRIPTS: [&str; 10] = [STAGES[0].0, STAGES[1].0, STAGES[2].0, STAGES[3].0, STAGES[4].0, STAGES[5].0, STAGES[6].0, STAGES[7].0, STAGES[8].0, STAGES[9].0];
const POKEMON_STAGE: &str = "Pokémon";
const FIELD_STAGE: &str = "scenery";
const WORLD_STAGE: &str = "the world";

/// The Let's Go import stage the output has reached among the scripts this run makes (`running`, in their order):
/// (1-based index among them, plain name). The stages that need nothing of each other run at once (0.17.2): import_all.py prints
/// "== <script> ..." as one begins and "== <script> took N s" as it ends, so the stage shown is the first of them that has begun
/// and not ended (the long one; one after another, the only one running), else the last that was printed.
fn letsgo_stage(output: &str, running: &[&str]) -> Option<(usize, &'static str)> {
    letsgo_stage_of(output, running, true)
}

/// `letsgo_stage`; with `or_last` false only a stage that began and did not end is named (a stage that has ended is never the one that stopped).
fn letsgo_stage_of(output: &str, running: &[&str], or_last: bool) -> Option<(usize, &'static str)> {
    let (mut began, mut ended, mut last) = (vec![false; running.len()], vec![false; running.len()], None);
    for line in output.lines().filter(|l| l.starts_with("== ")) {
        if let Some(i) = running.iter().position(|script| line.contains(script)) {
            last = Some(i);
            if line.contains(" took ") {
                ended[i] = true;
            } else {
                began[i] = true;
            }
        }
    }
    let i = (0..running.len()).find(|&i| began[i] && !ended[i]).or(if or_last { last } else { None })?;
    STAGES.iter().find(|(script, _)| script == &running[i]).map(|(_, name)| (i + 1, *name))
}

/// What Setup does with one of its shortcut places: make it (the player wants it), remove Setup's own (the player unticked the box),
/// or leave it as it is (`--no-shortcuts`: the flag says do not touch shortcuts).
#[derive(Debug, PartialEq)]
enum ShortcutAction {
    Make,
    RemoveOurs,
    Leave,
}

fn shortcut_action(leave_shortcuts: bool, wanted: bool) -> ShortcutAction {
    if leave_shortcuts {
        ShortcutAction::Leave
    } else if wanted {
        ShortcutAction::Make
    } else {
        ShortcutAction::RemoveOurs
    }
}

/// Applies the plan's shortcut choice to Setup's own shortcut places under `start` (Start menu programs) and `desk` (Desktop).
fn apply_shortcuts(plan: &Plan, start: Option<&Path>, desk: Option<&Path>) -> Result<(), String> {
    let dir = &plan.dir;
    let game = dir.join(GAME_EXE);
    let icon = dir.join(ICON_FILE);
    let setup = dir.join(SETUP_EXE);
    for lnk in system::shortcut_paths_in(start, desk) {
        let in_start = start.is_some_and(|s| lnk.starts_with(s));
        let in_desk = desk.is_some_and(|d| lnk.starts_with(d));
        let wanted = (in_start && plan.start_menu) || (in_desk && plan.desktop);
        match shortcut_action(plan.leave_shortcuts, wanted) {
            ShortcutAction::Leave => continue,
            ShortcutAction::RemoveOurs => {
                // Only remove our own shortcut (unticked box); one for another copy stays.
                if system::shortcut_points_into(&lnk, dir) {
                    std::fs::remove_file(&lnk).map_err(|e| cx_err("removing a shortcut", &format!("{}: {e}", lnk.display())))?;
                }
                continue;
            }
            ShortcutAction::Make => {}
        }
        let is_setup = lnk.file_stem().is_some_and(|s| s.to_string_lossy().ends_with("Setup"));
        let (target, desc) = if is_setup {
            (&setup, format!("Add game files to {APP_NAME}, or remove it"))
        } else {
            (&game, format!("Play {APP_NAME}"))
        };
        if is_setup && !setup.exists() {
            continue;
        }
        system::shortcut(&lnk, target, "", &icon, &desc).map_err(|e| cx_err("adding shortcuts", &e))?;
    }
    Ok(())
}

fn finish_install(plan: &Plan, cx: &mut Ctx) -> Result<(), String> {
    if !plan.leave_shortcuts {
        cx.activity("Adding shortcuts", None);
    }
    apply_shortcuts(plan, system::start_menu_dir().as_deref(), system::desktop_dir().as_deref())?;
    let mut archive = plan.source.open()?;
    let version = payload::version(&mut archive);
    let made = payload::made(&mut archive);
    if plan.register {
        plan.registry.register(&plan.dir, &version, made, system::folder_size(&plan.dir) / 1024).map_err(|e| cx_err("registering the game with Windows", &e))?;
        cx.log(if plan.leave_shortcuts { "uninstall entry added; shortcuts left as they are (--no-shortcuts)" } else { "shortcuts and uninstall entry added" });
    } else {
        cx.log(if plan.leave_shortcuts { "shortcuts left as they are (--no-shortcuts); no uninstall entry (--no-register)" } else { "shortcuts added; no uninstall entry (--no-register)" });
    }
    Ok(())
}

/// Removes the game. `keep_save` keeps config.ini and native-state.json in the folder.
pub fn uninstall(dir: &Path, keep_save: bool, registry: &system::Registry) -> Result<(), String> {
    // Never empty a folder that isn't an install of the game.
    if !dir.join(GAME_EXE).exists() && !dir.join(system::MARKER).exists() {
        return Err(format!("{} doesn't contain {APP_NAME}, so nothing was removed.", dir.display()));
    }
    if system::in_use(&dir.join(GAME_EXE)) {
        return Err(format!("{APP_NAME} is running. Close the game and try again."));
    }
    // Remove only what setup put there: the top-level names in the marker (the game files), the
    // folders imports write into, setup's own files, and the save unless it is kept. Anything
    // else the player put in the folder (screenshots, notes) stays.
    let installed: Vec<String> = std::fs::read_to_string(dir.join(system::MARKER))
        .map(|t| t.lines().map(str::trim).filter(|l| !l.is_empty()).map(str::to_owned).collect())
        .unwrap_or_else(|_| fallback_install_names());
    let me = std::env::current_exe().ok();
    let mut running_inside = false;
    let mut stuck: Vec<String> = Vec::new();
    for entry in std::fs::read_dir(dir).map_err(|e| e.to_string())?.flatten() {
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().into_owned();
        let save = system::is_save_file(&name);
        let ours = installed.iter().any(|n| n.eq_ignore_ascii_case(&name)) || system::is_setup_file(&name) || save;
        // The marker stays with a kept save, so the folder is recognised on the next install.
        if !ours || (keep_save && (save || name == system::MARKER)) || name == system::MARKER {
            continue;
        }
        if me.as_ref().is_some_and(|m| same_file(m, &path)) {
            running_inside = true;
            continue;
        }
        let removed = if path.is_dir() { std::fs::remove_dir_all(&path) } else { std::fs::remove_file(&path) };
        if removed.is_err() {
            stuck.push(name);
        }
    }
    // Something was in use: keep the marker, shortcuts and Add/Remove entry so the player can
    // simply try again once it's closed.
    if !stuck.is_empty() {
        return Err(format!("Setup couldn't remove {} (in use). Close any program using it and try again.", stuck.join(", ")));
    }
    if !keep_save {
        let _ = std::fs::remove_file(dir.join(system::MARKER));
    }
    for lnk in system::shortcut_paths() {
        if system::shortcut_points_into(&lnk, dir) {
            let _ = std::fs::remove_file(lnk);
        }
    }
    // The Add/Remove Programs entry is removed only when it describes this folder.
    if registry.installed().is_none_or(|(registered, _)| same_file(&registered, dir) || registered == dir) {
        registry.unregister();
    }
    sweep_leftovers(registry);
    if running_inside {
        // Waits for this window to close, then removes Setup.exe and the folder if it is empty.
        system::delete_after_exit(&dir.join(SETUP_EXE), dir);
    } else {
        let _ = std::fs::remove_dir(dir); // only succeeds when nothing is left
    }
    Ok(())
}

/// Removes what an interrupted run could have left (setup killed, sleep, power loss): the
/// temporary work folder with its unpacked game data and title keys, and the old raw-output
/// files. Called when setup starts (only one setup runs at a time) and on uninstall.
pub fn sweep_leftovers(registry: &system::Registry) {
    let temp = std::env::temp_dir();
    // A run that was killed left its work folder: what it had made is kept first (D-1426).
    crate::goes_on::keep(&temp.join(format!("{APP_NAME} setup")));
    let _ = std::fs::remove_dir_all(temp.join(format!("{APP_NAME} setup")));
    if let Some((dir, _)) = registry.installed() {
        crate::goes_on::keep(&dir.join(".setup-work"));
        let _ = std::fs::remove_dir_all(dir.join(".setup-work"));
    }
    // A work folder next to an install that never got registered (setup died first).
    if let Ok(noted) = std::fs::read_to_string(work_note()) {
        let noted = PathBuf::from(noted.trim());
        if noted.file_name().is_some_and(|n| n == ".setup-work") {
            crate::goes_on::keep(&noted);
            let _ = std::fs::remove_dir_all(&noted);
        }
        if !noted.exists() {
            let _ = std::fs::remove_file(work_note());
        }
    }
    if let Ok(entries) = std::fs::read_dir(&temp) {
        for e in entries.flatten() {
            let name = e.file_name().to_string_lossy().into_owned();
            if name.starts_with("fr3d-setup-") && name.ends_with(".out") {
                let _ = std::fs::remove_file(e.path());
            }
        }
    }
}

/// What an install made before setup wrote its marker (none exist yet; kept as a safe default).
fn fallback_install_names() -> Vec<String> {
    [GAME_EXE, ICON_FILE, "data", "assets", "licenses", "libgcc_s_seh-1.dll", "libstdc++-6.dll", "libwinpthread-1.dll"]
        .iter()
        .map(|s| s.to_string())
        .collect()
}

/// Top-level names the payload installs (`game/<name>/...`), for the marker.
fn payload_top_names(archive: &mut payload::Archive) -> Vec<String> {
    let mut names: Vec<String> = (0..archive.len())
        .filter_map(|i| {
            let f = archive.by_index(i).ok()?;
            let name = f.name().ok()?.into_owned();
            let rel = name.strip_prefix("game/")?;
            rel.split('/').next().filter(|s| !s.is_empty()).map(str::to_owned)
        })
        .collect();
    names.sort();
    names.dedup();
    names
}

#[cfg(test)]
mod tests {
    #[test]
    fn lets_gos_effects_made_again_keep_brilliant_diamonds_made_moves() {
        let dir = std::env::temp_dir().join(format!("fr3d-bdmoves-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let (old, new) = (dir.join("old"), dir.join("new"));
        let put = |root: &std::path::Path, name: &str, text: &str| {
            std::fs::create_dir_all(root.join(name).parent().unwrap()).unwrap();
            std::fs::write(root.join(name), text).unwrap();
        };
        put(&old, "made/172.json", r#"{"move":{"game":"bdsp"}}"#);
        put(&old, "made/26.json", r#"{"move":{"game":"lgpe"}}"#);
        put(&old, "made/pictures/bd-flame.png", "p");
        put(&old, "made/pictures/smoke.png", "old");
        put(&old, "made/models/bd-wheel.glb", "m");
        put(&old, "made/sounds/bd-7.wav", "s");
        put(&old, "made/sounds/lg-7.wav", "old");
        put(&new, "made/53.json", "new");
        assert_eq!(super::keep_bdsp_moves(&old, &new), Ok(1));
        for kept in ["made/172.json", "made/pictures/bd-flame.png", "made/models/bd-wheel.glb", "made/sounds/bd-7.wav", "made/53.json"] {
            assert!(new.join(kept).is_file(), "{kept}");
        }
        assert!(!new.join("made/26.json").exists() && !new.join("made/pictures/smoke.png").exists() && !new.join("made/sounds/lg-7.wav").exists(), "what Let's Go made is made again, not carried");
        // No folder yet (the first effects import): nothing to keep.
        assert_eq!(super::keep_bdsp_moves(&dir.join("none"), &new), Ok(0));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// 0.4.0 release review, finding 8: the importer prints its count as its very last line and
    /// exits; the count must still reach the result and the import note. A real helper process prints
    /// a stage line, then the count, then ends at once.
    #[test]
    fn the_count_printed_last_is_read_after_the_tool_ends() {
        let st: super::Shared = Default::default();
        let cancel = std::sync::atomic::AtomicBool::new(false);
        let repaint = || {};
        let mut cx = super::Ctx { st: &st, cancel: &cancel, repaint: &repaint, log: None, began: std::time::Instant::now(), stop: None, stopped: Vec::new() };
        let mut cmd = crate::system::hidden("cmd");
        cmd.args(["/C", "echo == import_letsgo_pokemon.py & echo pokemon: 130 of 151 Pokemon added (not added: mr_mime, ditto); 1.0 MB of models; 1 s"]);
        let mut ticks_saw_count = false;
        let output = super::run_tool_with(&mut cmd, &mut cx, false, |_, seen| ticks_saw_count |= seen.contains("pokemon: ")).unwrap();
        assert_eq!(output.last().map(String::as_str), Some("pokemon: 130 of 151 Pokemon added (not added: mr_mime, ditto); 1.0 MB of models; 1 s"));
        assert_eq!(super::pokemon_count(&output), "130 of 151 Pokémon added. Not added: Mr Mime, Ditto.");
        // The ticks only ever see stage lines and the last field and pokemon progress lines: the count can't come from them.
        assert!(!ticks_saw_count);
        assert_eq!(super::pokemon_count(&["== x".to_string()]), "");
        // The importer prints its fine-tune rows after the count: the count is still the count (0.10.1 showed the
        // player "... are ready. fine-tune rows {'eye_pair_step': 1} (table 860144a21521).").
        let with_rows = ["pokemon: 151 of 151 Pokemon added; 215.6 MB of models; 150 s".to_string(), "pokemon: fine-tune rows {'eye_pair_step': 1} (table 860144a21521)".to_string()];
        assert_eq!(super::pokemon_count(&with_rows), "151 of 151 Pokémon added.");
        assert_eq!(super::pokemon_count(&with_rows[1..]), "", "a line that is no count is no count");
    }

    use super::*;

    /// The owner's Setup measured 17 minutes for an update and 36 for every place made (D-1654): no text promises him an hour.
    #[test]
    fn every_text_that_gives_lets_gos_time_says_half_an_hour() {
        for (name, text) in [("ui.rs", include_str!("ui.rs")), ("install.rs", include_str!("install.rs")), ("README.md", include_str!("../../README.md"))] {
            let left = text.replace(concat!("half an hour", " or more"), "").replace(concat!("quarter of an hour", " or more"), "");
            assert!(!left.contains(concat!("an hour", " or more")), "{name} still says an hour");
        }
        assert!(include_str!("ui.rs").contains(concat!("It takes about a minute, or half an hour", " or more with Let's Go")));
    }

    /// A stop for memory or a full disk says so (before: "couldn't build the Let's Go models from your game files", as if the files were bad), and no
    /// stop or disk message runs past two lines of the window.
    #[test]
    fn a_stop_says_why_in_two_lines() {
        let stop = |cause: &str| Stop { stages: "== import_letsgo_rooms.py".into(), script: Some("import_letsgo_rooms.py".into()), cause: Some(cause.into()) };
        let memory = letsgo_stop_message(Some(&stop("MemoryError: rooms: PalletTown ran out of memory: close other programs (a browser, a game) and run Setup again")), &[]);
        assert_eq!(memory, "Setup ran out of memory while building the rooms. Close other programs and run Setup again.");
        let disk = letsgo_stop_message(Some(&stop("OSError: [Errno 28] No space left on device")), &[]);
        assert_eq!(disk, "The disk filled up while Setup was building the rooms. Free some space and run Setup again.");
        let mut all = vec![memory, disk, UNEXPECTED_STOP.to_string(), quiet_line(999), letsgo_space_message(true, 99 << 30), letsgo_space_message(false, 99 << 30)];
        for (file, _) in STAGES {
            let s = Stop { stages: format!("== {file}"), script: Some(file.into()), cause: None };
            all.push(format!("{} The next run goes on, without unpacking.", letsgo_stop_message(Some(&s), &[])));
        }
        let guard = crate::testdir::TestDir::new("copy-text");
        let (from, to) = (guard.path().join("made"), guard.path().join("game/assets/letsgo"));
        std::fs::create_dir_all(&from).unwrap();
        std::fs::write(from.join("pallet_town_things.glb"), b"glb").unwrap();
        all.push(replace_dir_with(&from, &to, Some(1), &|a, b| std::fs::copy(a, b)).unwrap_err());
        let failed = replace_dir_with(&from, &to, None, &|_, _| Err(std::io::Error::other("in use by another program"))).unwrap_err();
        assert!(failed.contains("pallet_town_things.glb") && !failed.contains("copy-text"), "the file's own name, no folder: {failed}");
        all.push(failed);
        let longest = all.iter().max_by_key(|m| m.chars().count()).unwrap();
        assert!(longest.chars().count() <= 170, "{} letters: {longest}", longest.chars().count());
    }

    /// An update that reuses the kept unpacked game unpacks nothing: its disk refusal does not say it does.
    #[test]
    fn a_reused_unpack_is_not_called_an_unpack_by_the_disk_refusal() {
        assert!(letsgo_space_message(false, 11 << 30).contains("needs about 11 GB while it unpacks"));
        let kept = letsgo_space_message(true, 11 << 30);
        assert!(kept.contains("needs about 11 GB") && !kept.contains("unpack"), "{kept}");
    }

    /// The figure is the sum of the parts on the drive at the worst moment, for the real files' 4,294 MiB of program: a first install, a run that
    /// reuses the kept unpacked game, and files so large that the unpack itself is the worst moment.
    #[test]
    fn a_pc_short_of_memory_is_told_before_the_run() {
        let note = super::world_memory_note(Some((3 << 30) - 1)).unwrap();
        assert!(note.contains("needs about 3 GB of free memory") && note.contains("this PC has 2.9 GB free now"), "{note}");
        assert!(super::world_memory_note(Some(3 << 30)).is_none());
        assert!(super::world_memory_note(None).is_none(), "a PC that does not say is not warned");
    }

    #[test]
    fn lets_gos_disk_figure_is_counted_from_the_parts() {
        let program = 4_294u64 << 20;
        // Nothing kept: the unpacked game and what is made are more than the two copies at the unpack.
        // (2.0.0: the made world is one of the parts Setup makes, so a whole import counts it beside the rest: 10 and 6 GB before.)
        // (The made moves are counted too: with these program files the worst moment passes 12 GB.)
        let made = letsgo_made(&LETSGO_SCRIPTS);
        assert!(made > LETSGO_MADE);
        assert_eq!(letsgo_peak(program, false), program + made + LETSGO_SPARE);
        assert_eq!(letsgo_peak(program, false).div_ceil(1 << 30), 13);
        // The unpacked game is kept: only what is made.
        assert_eq!(letsgo_peak(program, true), made + LETSGO_SPARE);
        assert_eq!(letsgo_peak(program, true).div_ceil(1 << 30), 8);
        // Larger program files: the unpack is the peak.
        assert_eq!(letsgo_peak(8 << 30, false), (16 << 30) + LETSGO_SPARE);
    }

    /// What Setup says beside the chosen files, and its refusal, with the made world among what is made: the figures are the
    /// check's own, and the peak is no longer said to be the unpack's.
    #[test]
    fn what_setup_says_of_lets_gos_disk_counts_the_made_world() {
        let program = 4_294u64 << 20;
        let note = letsgo_note(program);
        // (13 and 12 since the made moves are counted: 12 and 11 without them.)
        assert!(note.contains("needs about 13 GB of free space while it unpacks and is made"), "{note}");
        assert!(note.contains("Afterwards it uses about 12 GB"), "{note}");
        let fresh = letsgo_space_message(false, 12 << 30);
        assert!(fresh.contains("needs about 12 GB while it unpacks and is made"), "{fresh}");
    }

    /// The free-disk check asks for what the stage holds at its peak: the copies of the program files and the unpacked game beside them
    /// (12.4 GB for the real files), never only the copies.
    #[test]
    fn brilliant_diamonds_disk_check_asks_for_the_copies_and_the_unpacked_game_together() {
        let nsp = |size: u64, update: bool| crate::files::Nsp {
            path: "bd.nsp".into(),
            game: crate::files::Game::BrilliantDiamond,
            update,
            rights_id: [0; 16],
            title_key: [0; 16],
            program: crate::files::Entry { name: "p.nca".into(), offset: 0, size },
            version: None,
        };
        let bd = Bdsp { game: nsp(4_610_588_672, false), update: Some(nsp(2_740_371_456, true)), keys: crate::files::Keys { path: "prod.keys".into(), count: 2 } };
        let peak = 4_610_588_672 + 2_740_371_456 + 5_060_000_000;
        assert!(bdsp_space(&bd) >= peak + (1 << 30), "the peak is the copies plus the unpacked game, and room for the models");
        assert!(bdsp_space(&bd) > 12_400_000_000, "more than the 12.4 GB the stage writes");
        let alone = Bdsp { update: None, ..bd };
        assert!(bdsp_space(&alone) >= 4_610_588_672 + 5_060_000_000, "no update: still the unpacked game");
    }

    fn bd_for_test(keys: &Path) -> Bdsp {
        let nsp = |name: &str, size: u64, update: bool| crate::files::Nsp {
            path: name.into(),
            game: crate::files::Game::BrilliantDiamond,
            update,
            rights_id: [0; 16],
            title_key: [0; 16],
            program: crate::files::Entry { name: "p.nca".into(), offset: 0, size },
            version: None,
        };
        Bdsp { game: nsp("bd.nsp", 4_610_588_672, false), update: Some(nsp("bd-update.nsp", 2_740_371_456, true)), keys: crate::files::Keys { path: keys.into(), count: 2 } }
    }

    /// Runs the stage with a fake runner that records each helper command line and answers by `answer(index, line)`; returns the commands, the
    /// result and the setup log's text.
    fn run_bd_stage(
        tag: &str,
        free: Option<u64>,
        kinds: Option<Vec<String>>,
        mut answer: impl FnMut(usize, &str, &mut Ctx) -> Result<Vec<String>, String>,
    ) -> (Vec<String>, Result<(), String>, String) {
        let st: Shared = Default::default();
        let cancel = std::sync::atomic::AtomicBool::new(false);
        let repaint = || {};
        let dir = std::env::temp_dir().join(format!("fr3d-bd-stage-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let log_path = dir.join("setup-log.txt");
        let keys = dir.join("prod.keys");
        std::fs::write(&keys, "header_key = 00112233445566778899aabbccddeeff00112233445566778899aabbccddeeff\n").unwrap();
        let bd = bd_for_test(&keys);
        let mut cx = Ctx { st: &st, cancel: &cancel, repaint: &repaint, log: Some(File::create(&log_path).unwrap()), began: std::time::Instant::now(), stop: None, stopped: Vec::new() };
        let mut commands: Vec<String> = Vec::new();
        let mut run = |cx: &mut Ctx, cmd: &mut std::process::Command| {
            let line = cmd.get_args().map(|a| a.to_string_lossy().into_owned()).collect::<Vec<_>>().join(" ");
            let line = line.split_once("bdsp_import.py ").map_or(line.clone(), |(_, rest)| rest.to_string());
            commands.push(line.clone());
            answer(commands.len() - 1, &line, cx)
        };
        let result = import_bdsp_with(&bd, &dir.join("game"), &dir.join("work"), &mut cx, kinds.as_deref(), free, &mut run, None);
        drop(cx);
        let log = std::fs::read_to_string(&log_path).unwrap();
        let _ = std::fs::remove_dir_all(&dir);
        (commands, result, log)
    }

    /// A row that names "moves" runs the stage for the moves alone: every helper is told so, and none is given a kind.
    #[test]
    fn a_moves_only_run_tells_the_reader_and_the_importer() {
        let (commands, result, _) = run_bd_stage("moves-only", Some(40 << 30), Some(vec!["moves".into()]), |_, _, _| Ok(vec![]));
        assert!(result.is_ok() && commands.len() == 2, "{commands:?}");
        assert!(commands.iter().all(|c| c.split(' ').any(|a| a == "--moves") && !c.contains("--kinds")), "{commands:?}");
    }

    /// The moves' own sounds: every helper is told where Setup's decoder lies (a helper that finds none there makes no sounds).
    #[test]
    fn every_helper_is_told_where_the_sound_decoder_lies() {
        let cmd = super::python_cmd(Path::new("made-up"), "tools/letsgo/bdsp_import.py");
        let told = cmd.get_envs().find(|(k, _)| *k == "FR3D_VGMSTREAM").and_then(|(_, v)| v);
        assert_eq!(told.map(PathBuf::from), Some(Path::new("made-up").join("importer/vgmstream/vgmstream-cli.exe")));
    }

    /// D-1454: both ways of making the models are told to record what is whole and to take up what a stopped Setup made.
    #[test]
    fn the_models_runs_are_told_to_go_on_from_a_stop() {
        for reader_fails in [false, true] {
            let dir = crate::testdir::TestDir::new(&format!("bd-goes-on-{reader_fails}"));
            let keys = dir.path().join("prod.keys");
            std::fs::write(&keys, "header_key = 00\n").unwrap();
            let bd = bd_for_test(&keys);
            let cancel = AtomicBool::new(false);
            let mut told: Vec<bool> = Vec::new();
            let mut run = |_: &mut Ctx, cmd: &mut std::process::Command| {
                told.push(cmd.get_envs().any(|(k, v)| k == "FR3D_LETSGO_GOES_ON" && v.is_some_and(|v| v == "1")));
                if reader_fails && told.len() == 1 {
                    return Err("helper exit code 1".into());
                }
                Ok(vec![])
            };
            let result = with_cx(&cancel, |cx| import_bdsp_with(&bd, &dir.path().join("game"), &dir.path().join("work"), cx, None, Some(40 << 30), &mut run, None));
            assert_eq!(result, Ok(()));
            assert_eq!(told, [false, true], "the models' run, after the reading or instead of it");
        }
    }

    /// What a stopped Setup made beside Let's Go and had not taken in is in the install: a run with nothing beside goes on in that folder, takes it in
    /// and removes it.
    #[test]
    fn models_a_stopped_run_left_beside_are_gone_on_with_and_taken_in() {
        let dir = crate::testdir::TestDir::new("beside-left");
        let keys = dir.path().join("prod.keys");
        std::fs::write(&keys, "header_key = 00\n").unwrap();
        let bd = bd_for_test(&keys);
        let game = dir.path().join("game");
        let made = bd_made_dir(&game);
        std::fs::create_dir_all(made.join("models")).unwrap();
        let cancel = AtomicBool::new(false);
        let mut commands: Vec<String> = Vec::new();
        let mut run = |_: &mut Ctx, cmd: &mut std::process::Command| {
            commands.push(cmd.get_args().map(|a| a.to_string_lossy().into_owned()).collect::<Vec<_>>().join(" "));
            Ok(vec![])
        };
        let result = with_cx(&cancel, |cx| import_bdsp_with(&bd, &game, &dir.path().join("work"), cx, None, Some(40 << 30), &mut run, None));
        assert_eq!(result, Ok(()));
        assert!(commands[1].ends_with(&*made.to_string_lossy()), "{commands:?}");
        assert!(commands[2].contains("--take-made"), "{commands:?}");
        assert!(!made.exists());
    }

    /// Beside Let's Go: a models' run that died (no list written) leaves what it made and its records for the next run; one that only failed some kinds
    /// hands over what it made with the records.
    #[test]
    fn a_models_run_that_failed_beside_keeps_what_it_made() {
        for listed in [false, true] {
            let dir = crate::testdir::TestDir::new(&format!("beside-died-{listed}"));
            let keys = dir.path().join("prod.keys");
            std::fs::write(&keys, "header_key = 00\n").unwrap();
            let bd = bd_for_test(&keys);
            let game = dir.path().join("game");
            std::fs::create_dir_all(bd_made_dir(&game).join("models")).unwrap();
            if listed {
                std::fs::write(bd_made_list(&game), "[]").unwrap();
            }
            let stop = Stop { cause: Some("bdsp: no".into()), script: None, stages: String::new() };
            let mut beside = BdBeside::Done { built: true, end: Err(ToolFailed { message: "helper exit code 1".into(), stop }), work: dir.path().join("work") };
            let cancel = AtomicBool::new(false);
            let mut commands: Vec<String> = Vec::new();
            let mut run = |_: &mut Ctx, cmd: &mut std::process::Command| {
                commands.push(cmd.get_args().map(|a| a.to_string_lossy().into_owned()).collect::<Vec<_>>().join(" "));
                Ok(vec![])
            };
            let result = with_cx(&cancel, |cx| import_bdsp_with(&bd, &game, &dir.path().join("work"), cx, None, Some(40 << 30), &mut run, Some(&mut beside)));
            assert!(result.is_err());
            if listed {
                assert!(commands[0].contains("--take-made") && commands[0].ends_with("--keep-records"), "{commands:?}");
                assert!(!bd_made_dir(&game).exists());
            } else {
                assert!(commands.is_empty(), "{commands:?}");
                assert!(bd_made_dir(&game).is_dir());
            }
        }
    }

    /// What waits beside is cleared by the game's own rule: records made from other game files go, the same files keep them.
    #[test]
    fn records_waiting_beside_made_from_other_files_are_removed() {
        let dir = crate::testdir::TestDir::new("beside-stale");
        let game = dir.path().join("game");
        bd_begin_made(&game, "these files");
        let records = bd_made_dir(&game).join("models").join(".made");
        let record = records.join("bd-bd0152.json");
        std::fs::write(&record, "{}").unwrap();
        bd_begin_made(&game, "these files");
        assert!(record.is_file(), "the same run goes on");
        bd_begin_made(&game, "other files");
        assert!(!record.exists());
    }

    /// The reader works: the stage asks for the small share, runs the read-in-place step and then the importer on the folder it wrote; no copy, no
    /// hactool, no unpack is asked of anything.
    #[test]
    fn a_working_reader_means_no_copy_and_no_unpack() {
        let (commands, result, log) = run_bd_stage("works", Some(3 << 30), None, |_, _, _| Ok(vec![]));
        assert_eq!(result, Ok(()));
        assert_eq!(commands.len(), 2, "{commands:?}");
        assert!(commands[0].contains("--read-in-place") && commands[0].contains("--nsp=bd.nsp") && commands[0].contains("--update-nsp=bd-update.nsp"), "{}", commands[0]);
        assert!(commands[1].contains("romfs") && !commands[1].contains("--nsp") && commands[1].ends_with("assets"), "the importer runs on the folder: {}", commands[1]);
        assert!(commands.iter().all(|c| !c.contains("hactool")), "no unpack tool: {commands:?}");
        assert!(!log.contains("unpacking instead"));
    }

    /// A reader that raises: one plain line in the log, then exactly today's single command, the unpack, with the kinds as before.
    #[test]
    fn a_reader_that_raises_leaves_one_plain_line_and_the_unpack_as_today() {
        let kinds = Some(vec!["152".to_string(), "153".to_string()]);
        let (commands, result, log) = run_bd_stage("raises", Some(40 << 30), kinds, |i, _, cx| {
            if i == 0 {
                cx.stop = Some(Stop { cause: Some("bdsp: the keys file does not fit this game".into()), script: None, stages: String::new() });
                Err("helper exit code 1".into())
            } else {
                Ok(vec![])
            }
        });
        assert_eq!(result, Ok(()));
        assert_eq!(commands.len(), 2, "{commands:?}");
        assert!(commands[0].contains("--read-in-place"));
        assert!(
            commands[1].starts_with("--nsp=bd.nsp --update-nsp=bd-update.nsp --keys=") && commands[1].contains(" --work=") && commands[1].contains("--hactool=")
                && commands[1].contains("--kinds=152,153 --no-balls") && commands[1].ends_with("assets") && !commands[1].contains("--read-in-place"),
            "today's command: {}",
            commands[1]
        );
        let lines: Vec<&str> = log.lines().filter(|l| l.contains("unpacking instead")).collect();
        assert_eq!(lines, ["Brilliant Diamond: reading the game files directly did not work (the keys file does not fit this game); unpacking instead"]);
    }

    /// The way back that cannot get its room shows the stage's existing message; the first way's ask is the small one.
    #[test]
    fn the_disk_check_asks_the_small_share_first_and_the_large_one_only_on_the_way_back() {
        // 3 GB free: the first way runs (it needs 2 GB); when it fails the unpacked share (about 13 GB) is not there.
        let (commands, result, _) = run_bd_stage("disk-back", Some(3 << 30), None, |i, _, _| if i == 0 { Err("helper exit code 1".into()) } else { Ok(vec![]) });
        assert_eq!(commands.len(), 1, "no unpack is started without room: {commands:?}");
        let message = result.unwrap_err();
        assert!(message.starts_with("There isn't enough free disk space. Unpacking Brilliant Diamond needs about 13 GB while it unpacks;"), "{message}");
        // 1 GB free: not even the first way.
        let (commands, result, _) = run_bd_stage("disk-first", Some(1 << 30), None, |_, _, _| Ok(vec![]));
        assert!(commands.is_empty());
        assert!(result.unwrap_err().contains("needs about 2 GB"));
        // Free space unknown: runs, as before.
        let (commands, result, _) = run_bd_stage("disk-unknown", None, None, |_, _, _| Ok(vec![]));
        assert_eq!((commands.len(), result), (2, Ok(())));
    }

    /// A cancel while reading ends the stage as cancelled and does not start the unpack.
    #[test]
    fn a_cancel_while_reading_does_not_start_the_unpack() {
        let (commands, result, log) = run_bd_stage("cancel", None, None, |_, _, _| Err(CANCELLED.into()));
        assert_eq!(result, Err(CANCELLED.into()));
        assert_eq!(commands.len(), 1);
        assert!(!log.contains("unpacking instead"));
    }

    /// The keys file's text is in no line the stage writes to the log, on either way.
    #[test]
    fn the_keys_text_is_in_no_line_of_the_stages_log() {
        let key = "00112233445566778899aabbccddeeff";
        for (tag, first_fails) in [("keys-a", false), ("keys-b", true)] {
            let (_, _, log) = run_bd_stage(tag, None, None, |i, _, cx| {
                if i == 0 && first_fails {
                    cx.stop = Some(Stop { cause: Some("bdsp: the keys file does not fit this game".into()), script: None, stages: String::new() });
                    Err("helper exit code 1".into())
                } else {
                    Ok(vec![])
                }
            });
            assert!(!log.contains(key) && !log.contains("header_key"), "{log}");
        }
    }

    fn put(path: &Path, text: &str) {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }

    /// BUG-edbf03ba: a failed copy of the player's file says what went wrong. Before, every cause (disk full, access denied, file in use)
    /// said "Is it on a drive that's still connected?"; now only a file that is not found does.
    #[test]
    fn a_file_that_cannot_be_copied_says_why() {
        use std::io::{Error, ErrorKind};
        let said = |e: Error| super::file_failure("Your FireRed file", &e);
        let full = said(Error::from_raw_os_error(112));
        assert!(full.contains("enough room") && !full.contains("connected"), "{full}");
        assert!(said(Error::from_raw_os_error(39)).contains("enough room"));
        let busy = said(Error::from_raw_os_error(32));
        assert!(busy.contains("in use by another program") && !busy.contains("connected"), "{busy}");
        let denied = said(Error::from(ErrorKind::PermissionDenied));
        assert!(denied.contains("access is denied") && !denied.contains("connected"), "{denied}");
        let gone = said(Error::from(ErrorKind::NotFound));
        assert!(gone.contains("can't be found") && gone.contains("connected"), "{gone}");
        let other = said(Error::new(ErrorKind::InvalidData, "the device is not ready"));
        assert!(other.contains("the device is not ready") && !other.contains("connected"), "{other}");
    }

    /// Finding setup-replace-dir-deletes-assets-before-copy: a copy that fails half way (the file c.txt here, after the others were copied or not) leaves the game's old folder exactly as it
    /// was, leaves no half copy beside it, and names the file that failed. Before, the old folder was deleted first and the player was left with none.
    #[test]
    fn a_copy_that_fails_half_way_leaves_the_old_assets_in_place_and_names_the_file() {
        let guard = crate::testdir::TestDir::new("replace-fails");
        let root = guard.path().to_path_buf();
        let (from, to) = (root.join("made"), root.join("game/assets/music"));
        put(&from.join("a.txt"), "new a");
        put(&from.join("sub/b.txt"), "new b");
        put(&from.join("sub/c.txt"), "new c");
        put(&to.join("keep.txt"), "old keep");
        let failing = |a: &Path, b: &Path| {
            if b.file_name().is_some_and(|n| n == "c.txt") {
                Err(std::io::Error::new(std::io::ErrorKind::PermissionDenied, "in use by another program"))
            } else {
                std::fs::copy(a, b)
            }
        };
        let err = super::replace_dir_with(&from, &to, None, &failing).unwrap_err();
        assert!(err.contains("c.txt") && err.contains("in use by another program"), "it names the file and why: {err}");
        assert!(err.contains("earlier files are still in place"), "{err}");
        assert_eq!(std::fs::read_to_string(to.join("keep.txt")).unwrap(), "old keep", "the old folder is as it was");
        assert!(!to.join("a.txt").exists(), "no new file is mixed into the old folder");
        assert!(!super::beside(&to, ".new").exists() && !super::beside(&to, ".old").exists(), "no half copy and no .old is left");
    }

    /// #823: Let's Go's people and Pokémon made again (a whole import, or an update that makes both) without the Brilliant Diamond files. What the
    /// scripts make replaces the game's models folder whole; Brilliant Diamond's models live in it and no Let's Go script makes them. On the old
    /// rule (the work copy starts empty) they were lost, their group read as damaged and Setup asked for the files again; the work copy now
    /// starts with them, and their group stays up to date.
    #[test]
    fn a_lets_go_import_without_the_brilliant_diamond_files_keeps_their_models() {
        let guard = crate::testdir::TestDir::new("keep-bd");
        let root = guard.path().to_path_buf();
        let bd_state = |dir: &Path| crate::notes::status(dir).into_iter().find(|(r, _, _)| r.group == "bdsp_pokemon").map(|(_, s, _)| s);
        let manifest = |models: &Path| -> Vec<serde_json::Value> { serde_json::from_str(&std::fs::read_to_string(models.join("slice-models.json")).unwrap()).unwrap() };
        let keys = |list: &[serde_json::Value]| list.iter().map(|e| e["key"].as_str().unwrap().to_string()).collect::<Vec<_>>();
        // The game: Let's Go's RED and BULBASAUR, Brilliant Diamond's CHIKORITA (normal and shiny), Unown's letter B and the SAFARI BALL.
        let game = |name: &str| {
            let dir = root.join(name);
            let models = dir.join("assets/models");
            for (file, text) in [
                ("red/red.glb", "old red"),
                ("bulbasaur/bulbasaur.glb", "old bulbasaur"),
                ("bd0152/bd0152.glb", "chikorita"),
                ("bd0152/bd0152_shiny.glb", "shiny chikorita"),
                ("bd0201_f01/bd0201_f01.glb", "unown b"),
                ("ball_safari/ball_safari.glb", "safari ball"),
            ] {
                put(&models.join(file), text);
            }
            put(&models.join("slice-models.json"), r#"[
                {"key": "red", "file": "models/red/red.glb", "source": "letsgo"},
                {"key": "bulbasaur", "file": "models/bulbasaur/bulbasaur.glb", "dex": 1, "source": "letsgo"},
                {"key": "ball_safari", "file": "models/ball_safari/ball_safari.glb", "source": "bdsp", "moves": "static"},
                {"key": "chikorita", "bd_key": "bd0152", "file": "models/bd0152/bd0152.glb", "shiny_file": "models/bd0152/bd0152_shiny.glb", "dex": 152, "source": "bdsp"},
                {"key": "unown_b", "bd_key": "bd0201_f01", "file": "models/bd0201_f01/bd0201_f01.glb", "dex": 201, "form": 1, "form_of": "unown", "source": "bdsp"}
            ]"#);
            crate::notes::write(&dir, &[crate::notes::note("bdsp_pokemon", vec![], "")]).unwrap();
            (dir, models)
        };
        // What the people's and the Pokémon's scripts do over the work copy: write Let's Go's models and add their entries to its list by key.
        let scripts = |work: &Path| {
            put(&work.join("red/red.glb"), "new red");
            put(&work.join("bulbasaur/bulbasaur.glb"), "new bulbasaur");
            let mut list: Vec<serde_json::Value> = std::fs::read_to_string(work.join("slice-models.json")).ok().map_or_else(Vec::new, |t| serde_json::from_str(&t).unwrap());
            for e in [serde_json::json!({"key": "red", "file": "models/red/red.glb", "source": "letsgo"}), serde_json::json!({"key": "bulbasaur", "file": "models/bulbasaur/bulbasaur.glb", "dex": 1, "source": "letsgo"})] {
                match list.iter_mut().find(|x| x["key"] == e["key"]) {
                    Some(x) => *x = e,
                    None => list.push(e),
                }
            }
            put(&work.join("slice-models.json"), &serde_json::to_string_pretty(&list).unwrap());
        };
        let copy = |a: &Path, b: &Path| std::fs::copy(a, b);

        // The old rule: the work copy starts empty, and putting it in place loses Brilliant Diamond's models.
        let (before, before_models) = game("before");
        assert_eq!(bd_state(&before), Some(crate::notes::State::UpToDate));
        let work = root.join("work-before/models");
        scripts(&work);
        super::replace_dir_with(&work, &before_models, None, &copy).unwrap();
        assert_eq!(bd_state(&before), Some(crate::notes::State::Damaged), "the old rule loses them");

        // The rule: the work copy starts with them.
        let (dir, models) = game("after");
        let work = root.join("work/models");
        assert_eq!(super::keep_bdsp_models(&models, &work), Ok(3));
        scripts(&work);
        super::replace_dir_with(&work, &models, None, &copy).unwrap();
        assert_eq!(bd_state(&dir), Some(crate::notes::State::UpToDate), "kept, so Setup does not ask for the Brilliant Diamond files");
        assert_eq!(std::fs::read_to_string(models.join("bd0152/bd0152_shiny.glb")).unwrap(), "shiny chikorita");
        assert_eq!(std::fs::read_to_string(models.join("bd0201_f01/bd0201_f01.glb")).unwrap(), "unown b");
        assert_eq!(std::fs::read_to_string(models.join("ball_safari/ball_safari.glb")).unwrap(), "safari ball");
        assert_eq!(std::fs::read_to_string(models.join("red/red.glb")).unwrap(), "new red", "Let's Go's own are the new ones");
        let list = manifest(&models);
        assert_eq!(keys(&list), ["ball_safari", "chikorita", "unown_b", "red", "bulbasaur"], "each entry once");
        assert_eq!(list[1]["shiny_file"], "models/bd0152/bd0152_shiny.glb", "a kept entry is whole");

        // Kept into a list that holds one of the same key: Brilliant Diamond's replaces it, after the list's others.
        let work = root.join("work-again/models");
        put(&work.join("slice-models.json"), r#"[{"key": "chikorita", "file": "models/chikorita/old.glb"}, {"key": "red", "file": "models/red/red.glb"}]"#);
        assert_eq!(super::keep_bdsp_models(&models, &work), Ok(3));
        let list = manifest(&work);
        assert_eq!(keys(&list), ["red", "ball_safari", "chikorita", "unown_b"]);
        assert_eq!(list[2]["file"], "models/bd0152/bd0152.glb");
        // A game without Brilliant Diamond's models keeps nothing and writes nothing.
        let none = root.join("work-none/models");
        assert_eq!(super::keep_bdsp_models(&before_models, &none), Ok(0));
        assert_eq!(super::keep_bdsp_models(&root.join("no-game/assets/models"), &none), Ok(0));
        assert!(!none.exists());
    }

    /// A drive too short for the new files says how much is needed and free, before anything is copied or renamed.
    #[test]
    fn a_short_drive_says_how_much_is_needed_and_how_much_is_free_and_touches_nothing() {
        let guard = crate::testdir::TestDir::new("replace-short");
        let root = guard.path().to_path_buf();
        let (from, to) = (root.join("made"), root.join("game/assets/battle"));
        put(&from.join("big.bin"), &"x".repeat(3 << 20));
        put(&to.join("keep.txt"), "old keep");
        let err = super::replace_dir_with(&from, &to, Some(1 << 20), &|a, b| std::fs::copy(a, b)).unwrap_err();
        assert!(err.contains("need about 3 MB") && err.contains("1 MB are free"), "{err}");
        assert_eq!(std::fs::read_to_string(to.join("keep.txt")).unwrap(), "old keep");
        assert!(!super::beside(&to, ".new").exists());
    }

    /// The good path: the new files replace the old ones (an old file the new set lacks is gone), and neither `.new` nor `.old` is left.
    #[test]
    fn a_good_copy_swaps_the_new_assets_in_and_leaves_nothing_beside_them() {
        let guard = crate::testdir::TestDir::new("replace-good");
        let root = guard.path().to_path_buf();
        let (from, to) = (root.join("made"), root.join("game/assets/items"));
        put(&from.join("a.txt"), "new a");
        put(&from.join("sub/b.txt"), "new b");
        put(&to.join("gone.txt"), "old");
        super::replace_dir_with(&from, &to, Some(u64::MAX), &|a, b| std::fs::copy(a, b)).unwrap();
        assert_eq!(std::fs::read_to_string(to.join("sub/b.txt")).unwrap(), "new b");
        assert!(!to.join("gone.txt").exists());
        assert!(!super::beside(&to, ".new").exists() && !super::beside(&to, ".old").exists());
        // a folder that did not exist yet is made the same way
        let fresh = root.join("game/assets/music");
        super::replace_dir_with(&from, &fresh, None, &|a, b| std::fs::copy(a, b)).unwrap();
        assert_eq!(std::fs::read_to_string(fresh.join("a.txt")).unwrap(), "new a");
    }

    /// A run that stopped between the two renames (the old folder renamed away, the new one not yet in) leaves `<to>.old` and no `<to>`: the next run
    /// puts the old folder back before it does anything, so a copy that then fails still leaves the player's files.
    #[test]
    fn an_earlier_run_that_stopped_between_the_renames_is_put_back_first() {
        let guard = crate::testdir::TestDir::new("replace-leftover");
        let root = guard.path().to_path_buf();
        let (from, to) = (root.join("made"), root.join("game/assets/letsgo"));
        put(&from.join("a.txt"), "new a");
        put(&super::beside(&to, ".old").join("keep.txt"), "old keep");
        let err = super::replace_dir_with(&from, &to, None, &|_, _| Err(std::io::Error::other("locked"))).unwrap_err();
        assert!(err.contains("locked"), "{err}");
        assert_eq!(std::fs::read_to_string(to.join("keep.txt")).unwrap(), "old keep", "the earlier files were restored");
    }

    /// Rec 7: on one drive the made folder is renamed into place, not copied: the files are the new ones, the work folder is gone (nothing was written twice), and
    /// neither `.new` nor `.old` is left; the old folder's own files are gone.
    #[test]
    fn a_made_folder_on_the_games_drive_is_renamed_into_place_and_not_copied() {
        let guard = crate::testdir::TestDir::new("replace-rename");
        let root = guard.path().to_path_buf();
        let (from, to) = (root.join("made"), root.join("game/assets/letsgo"));
        put(&from.join("a.txt"), "new a");
        put(&from.join("sub/b.txt"), "new b");
        put(&to.join("gone.txt"), "old");
        let copies = std::cell::Cell::new(0);
        super::replace_dir_using(&from, &to, None, &|a, b| std::fs::rename(a, b), &|a, b| { copies.set(copies.get() + 1); std::fs::copy(a, b) }).unwrap();
        assert_eq!(copies.get(), 0, "no file was copied");
        assert_eq!(std::fs::read_to_string(to.join("sub/b.txt")).unwrap(), "new b");
        assert!(!to.join("gone.txt").exists(), "the old folder is replaced whole");
        assert!(!from.exists(), "the work folder was moved, not left beside a second copy");
        assert!(!super::beside(&to, ".new").exists() && !super::beside(&to, ".old").exists());
    }

    /// A drive too short for a COPY is no reason to refuse a rename: nothing new is written.
    #[test]
    fn a_rename_needs_no_free_space() {
        let guard = crate::testdir::TestDir::new("replace-rename-free");
        let root = guard.path().to_path_buf();
        let (from, to) = (root.join("made"), root.join("game/assets/models"));
        put(&from.join("big.bin"), &"x".repeat(3 << 20));
        super::replace_dir_using(&from, &to, Some(1), &|a, b| std::fs::rename(a, b), &|a, b| std::fs::copy(a, b)).unwrap();
        assert!(to.join("big.bin").is_file());
    }

    /// Another drive (or a folder a program holds): the rename fails, nothing was changed, and the copy runs as it always did.
    #[test]
    fn a_rename_that_cannot_be_done_falls_back_to_the_copy_with_the_old_folder_untouched() {
        let guard = crate::testdir::TestDir::new("replace-rename-fallback");
        let root = guard.path().to_path_buf();
        let (from, to) = (root.join("made"), root.join("game/assets/items"));
        put(&from.join("a.txt"), "new a");
        put(&to.join("keep.txt"), "old keep");
        let copies = std::cell::Cell::new(0);
        let cross_drive = |_: &Path, _: &Path| Err(std::io::Error::other("not the same drive"));
        super::replace_dir_using(&from, &to, Some(u64::MAX), &cross_drive, &|a, b| { copies.set(copies.get() + 1); std::fs::copy(a, b) }).unwrap();
        assert_eq!(copies.get(), 1, "the copy ran");
        assert_eq!(std::fs::read_to_string(to.join("a.txt")).unwrap(), "new a");
        assert!(from.join("a.txt").is_file(), "a copy leaves the work folder as it was");
        // and a copy that fails after a failed rename still leaves the old folder exactly as it was
        let to2 = root.join("game/assets/music");
        put(&to2.join("keep.txt"), "old keep 2");
        let err = super::replace_dir_using(&from, &to2, None, &cross_drive, &|_, _| Err(std::io::Error::other("locked"))).unwrap_err();
        assert!(err.contains("locked"), "{err}");
        assert_eq!(std::fs::read_to_string(to2.join("keep.txt")).unwrap(), "old keep 2");
    }

    /// An earlier run stopped between the two renames: `<to>.old` and no `<to>`; the rename path puts it back first, as the copy path does.
    #[test]
    fn an_earlier_stop_between_the_renames_is_put_back_before_a_rename_too() {
        let guard = crate::testdir::TestDir::new("replace-rename-leftover");
        let root = guard.path().to_path_buf();
        let (from, to) = (root.join("made"), root.join("game/assets/letsgo"));
        put(&from.join("a.txt"), "new a");
        put(&super::beside(&to, ".old").join("keep.txt"), "old keep");
        // the rename of the made folder into `.new` fails: the old folder must be back in place, not left as `.old`
        let err_rename = |_: &Path, _: &Path| Err(std::io::Error::other("held"));
        let err = super::replace_dir_using(&from, &to, None, &err_rename, &|_, _| Err(std::io::Error::other("locked"))).unwrap_err();
        assert!(err.contains("locked"), "{err}");
        assert_eq!(std::fs::read_to_string(to.join("keep.txt")).unwrap(), "old keep");
    }

    /// The setup log shows an importer's progress as it prints it (a stage, each scenery area as it begins and as it is made, each Pokemon kind), each with the seconds since
    /// setup began; its other lines are not progress. A real helper prints six lines and ends; the log has the four progress lines in order.
    #[test]
    fn an_importers_progress_lines_reach_the_setup_log_with_their_seconds() {
        let st: Shared = Default::default();
        let cancel = std::sync::atomic::AtomicBool::new(false);
        let repaint = || {};
        let dir = std::env::temp_dir().join(format!("fr3d-progress-log-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("setup-log.txt");
        let mut cx = Ctx { st: &st, cancel: &cancel, repaint: &repaint, log: Some(File::create(&path).unwrap()), began: std::time::Instant::now(), stop: None, stopped: Vec::new() };
        let mut cmd = crate::system::hidden("cmd");
        cmd.args(["/C", "echo == import_letsgo_field.py & echo field: pallet_town (1 of 3) & echo field memory: pallet_town 5 bytes at most & echo some other line & echo pokemon 7/151 squirtle: done & echo done"]);
        run_tool_with(&mut cmd, &mut cx, false, |_, _| {}).unwrap();
        drop(cx);
        let log = std::fs::read_to_string(&path).unwrap();
        let _ = std::fs::remove_dir_all(&dir);
        let progress: Vec<&str> = log.lines().filter(|l| l.contains("progress: ")).map(|l| l.split_once("progress: ").unwrap().1).collect();
        assert_eq!(progress, ["== import_letsgo_field.py", "field: pallet_town (1 of 3)", "field memory: pallet_town 5 bytes at most", "pokemon 7/151 squirtle: done"]);
        for l in log.lines().filter(|l| l.contains("progress: ")) {
            assert!(l.starts_with("[") && l.contains(" s] progress: "), "seconds first: {l}");
        }
    }

    #[test]
    fn pokemon_count_line_reads_plainly() {
        assert_eq!(super::pokemon_added("pokemon: 151 of 151 Pokemon added; 213.0 MB of models; 61 s"), "151 of 151 Pokémon added.");
        assert_eq!(
            super::pokemon_added("pokemon: 148 of 151 Pokemon added (not added: metapod, mr_mime, ditto); 210.4 MB of models; 59 s"),
            "148 of 151 Pokémon added. Not added: Metapod, Mr Mime, Ditto."
        );
        // BL-2949: empty words, a trailing "_" and a first letter of two bytes no longer panic.
        assert_eq!(
            super::pokemon_added("pokemon: 149 of 151 Pokemon added (not added: mr__mime, nidoran_, éclair, ); 1 s"),
            "149 of 151 Pokémon added. Not added: Mr Mime, Nidoran, Éclair."
        );
    }

    fn lines(text: &[&str]) -> Vec<String> {
        text.iter().map(|l| l.to_string()).collect()
    }

    /// What stopped a failed importer is its own last message, not the Python traceback chrome after it: import_all.py's stage prints its message and
    /// ends with a code, and import_all.py then prints a traceback of its own that ends in `subprocess.CalledProcessError`. A stage's own exception
    /// ends in its last line. Progress lines and blanks never are the cause; folder names are hidden; nothing but a line printed after the stage began.
    #[test]
    fn the_cause_of_a_stop_is_the_importers_last_message() {
        let rooms = lines(&[
            "== import_letsgo_rooms.py",
            "rooms: Route25_SeaCottage: the piece door at [3, 4] from the scene's part Door1 has no cell",
            "Traceback (most recent call last):",
            "  File \"C:\\Users\\bob\\AppData\\Local\\Temp\\FireRed Reforged 3D setup\\repo\\rust-prototype\\tools\\letsgo\\import_all.py\", line 85, in run",
            "    raise subprocess.CalledProcessError(code, [script, *args])",
            "subprocess.CalledProcessError: Command '['import_letsgo_rooms.py']' returned non-zero exit status 1.",
            "",
        ]);
        assert_eq!(stop_cause(&rooms).as_deref(), Some("rooms: Route25_SeaCottage: the piece door at [3, 4] from the scene's part Door1 has no cell"));
        // A stage that ends in an exception: its last line, after the progress that came before.
        let field = lines(&[
            "== import_letsgo_field.py",
            "field: route2 (3 of 40)",
            "Traceback (most recent call last):",
            "  File \"x.py\", line 1294, in make",
            "KeyError: 'route2_glb'",
            "Traceback (most recent call last):",
            "  File \"import_all.py\", line 85, in run",
            "subprocess.CalledProcessError: Command '['import_letsgo_field.py']' returned non-zero exit status 1.",
        ]);
        assert_eq!(stop_cause(&field).as_deref(), Some("KeyError: 'route2_glb'"));
        // Only progress, blanks and chrome: no cause is made up.
        assert_eq!(stop_cause(&lines(&["== import_letsgo_field.py", "field: pallet_town (1 of 3)", "pokemon 7/151 squirtle: done", "  ", ""])), None);
        assert_eq!(stop_cause(&[]), None);
        // A user's folder never reaches the line (a drive path, a share, a /Users/ path, a URL); the line is one line and at most 300 characters.
        let paths = lines(&["rooms: C:\\Users\\bob\\Games\\game.nsp: cannot read \\\\nas\\share\\a.glb or /Users/bob/x.glb (see http://x/y)"]);
        let cause = stop_cause(&paths).unwrap();
        assert_eq!(cause, "rooms: [path]/y)");
        assert!(!cause.contains("bob"));
        // A folder name with a space (a player's "John Smith") does not leak either: what is left is the last file name and the words after it.
        let spaced = stop_cause(&lines(&["rooms: C:\\Users\\John Smith\\AppData\\Local\\Temp\\a.glb: has no pieces"])).unwrap();
        assert_eq!(spaced, "rooms: [path]/a.glb: has no pieces");
        assert!(!spaced.contains("Smith"));
        assert_eq!(hide_paths("route2: ground quads on 10 cells, a/b is not a path"), "route2: ground quads on 10 cells, a/b is not a path", "a / that begins no path hides nothing");
        let long = lines(&[&format!("rooms: {}", "x".repeat(500))]);
        assert_eq!(stop_cause(&long).unwrap().chars().count(), 300);
        assert_eq!(stop_cause(&lines(&["rooms: a\tb"])).as_deref(), Some("rooms: a b"));
    }

    /// The player's message names the area the stopped stage builds, in plain words, beside the sentence it always was; with no stage begun it is that
    /// sentence alone.
    #[test]
    fn the_message_of_a_stopped_import_names_the_area() {
        let scripts = ["import_letsgo_field.py", "import_letsgo_rooms.py"];
        let stop = |stages: &str| Stop { cause: Some("rooms: x".into()), script: None, stages: stages.into() };
        let base = "Setup couldn't build the Let's Go models from your game files.";
        assert_eq!(letsgo_stop_message(Some(&stop("== import_letsgo_field.py\n== import_letsgo_field.py took 40 s\n== import_letsgo_rooms.py")), &scripts), format!("{base} It stopped while building the rooms."));
        assert_eq!(letsgo_stop_message(Some(&stop("== import_letsgo_field.py")), &scripts), format!("{base} It stopped while building the scenery."));
        assert_eq!(letsgo_stop_message(Some(&stop("")), &scripts), base);
        assert_eq!(letsgo_stop_message(None, &scripts), base);
        // import_all.py runs the scenery and the rooms at the same time: the stage that began first and did not end is the scenery, but the one it names as failed is the rooms.
        let both = Stop { cause: Some("rooms: x".into()), script: Some("import_letsgo_rooms.py".into()), stages: "== import_letsgo_field.py\n== import_letsgo_rooms.py".into() };
        assert_eq!(letsgo_stop_message(Some(&both), &scripts), format!("{base} It stopped while building the rooms."));
        // import_all.py itself failed after every stage that began had ended: no stage is named (a finished stage did not stop).
        assert_eq!(letsgo_stop_message(Some(&stop("== import_letsgo_field.py\n== import_letsgo_field.py took 40 s")), &scripts), base);
    }

    /// Stages that run at the same time: the rooms stage ends with its message while the scenery stage, not yet killed, prints a line of its own after
    /// it, and import_all.py's traceback comes last. The cause is the rooms stage's own message and the failed stage is the rooms; a count of how far the
    /// rooms had come is no cause.
    #[test]
    fn stages_running_together_do_not_mix_up_the_cause() {
        let out = lines(&[
            "== import_letsgo_field.py",
            "== import_letsgo_rooms.py",
            "rooms: Route25_SeaCottage (7 of 252)",
            "rooms: Route25_SeaCottage: the piece door has no cell",
            "route2: R2 ground quads on 10 cells",
            "Traceback (most recent call last):",
            "  File \"import_all.py\", line 85, in run",
            "subprocess.CalledProcessError: Command '['import_letsgo_rooms.py', '/x']' returned non-zero exit status 1.",
        ]);
        assert_eq!(failed_script(&out).as_deref(), Some("import_letsgo_rooms.py"));
        assert_eq!(stop_cause(&out).as_deref(), Some("rooms: Route25_SeaCottage: the piece door has no cell"));
        assert!(is_count("rooms: Route25_SeaCottage (7 of 252)") && !is_count("rooms: a (b of c)") && !is_count("rooms: x"));
        assert_eq!(failed_script(&lines(&["rooms: x"])), None);
        // A stage that ends in an exception after many ordinary lines with its own prefix: the exception is the cause, not the last census line.
        let raised = lines(&[
            "== import_letsgo_rooms.py",
            "rooms: R: census: walkable cells without ground 0 of 12",
            "Traceback (most recent call last):",
            "  File \"import_letsgo_rooms.py\", line 425, in kit",
            "KeyError: 'no kit model x'",
            "Traceback (most recent call last):",
            "  File \"import_all.py\", line 85, in run",
            "subprocess.CalledProcessError: Command '['import_letsgo_rooms.py']' returned non-zero exit status 1.",
        ]);
        assert_eq!(stop_cause(&raised).as_deref(), Some("KeyError: 'no kit model x'"));
    }

    /// Through a real helper process: it prints a stage line and its message and ends with a failure; `run_tool_with` still returns the failure, the
    /// cause is in `cx.stop` with the stage line, and the setup log carries "STOPPED: <cause>" after the helper's own lines. A helper that ends well
    /// leaves no stop.
    #[test]
    fn a_helper_that_stops_leaves_its_last_line_in_the_log_and_for_the_part() {
        let st: Shared = Default::default();
        let cancel = std::sync::atomic::AtomicBool::new(false);
        let repaint = || {};
        let dir = std::env::temp_dir().join(format!("fr3d-stop-log-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("setup-log.txt");
        let mut cx = Ctx { st: &st, cancel: &cancel, repaint: &repaint, log: Some(File::create(&path).unwrap()), began: std::time::Instant::now(), stop: None, stopped: Vec::new() };
        let mut cmd = crate::system::hidden("cmd");
        cmd.args(["/C", "echo == import_letsgo_rooms.py & echo rooms: Route25_SeaCottage: a piece has no cell & exit 1"]);
        let e = run_tool_with(&mut cmd, &mut cx, false, |_, _| {}).unwrap_err();
        assert_eq!(e, "helper exit code 1");
        let stop = cx.stop.clone().expect("a failed helper leaves its stop");
        assert_eq!(stop.cause.as_deref(), Some("rooms: Route25_SeaCottage: a piece has no cell"));
        assert!(stop.stages.contains("import_letsgo_rooms.py"));
        let mut ok = crate::system::hidden("cmd");
        ok.args(["/C", "echo fine"]);
        run_tool_with(&mut ok, &mut cx, false, |_, _| {}).unwrap();
        assert!(cx.stop.is_none(), "a helper that ends well leaves no stop");
        drop(cx);
        let log = std::fs::read_to_string(&path).unwrap();
        let _ = std::fs::remove_dir_all(&dir);
        assert!(log.contains("STOPPED: rooms: Route25_SeaCottage: a piece has no cell"), "{log}");
    }

    /// stop-named-not-fatal: a helper that ends with exit code 3 after naming the maps that stopped is no failure: its lines are in the log, `cx.stopped` holds
    /// each (map, step) for the notes, and the part is not stopped; exit code 3 with no such line, and any other code, still fail as before.
    #[test]
    fn a_helper_that_names_stopped_maps_and_ends_with_exit_3_is_not_a_failure() {
        let st: Shared = Default::default();
        let cancel = std::sync::atomic::AtomicBool::new(false);
        let repaint = || {};
        let dir = std::env::temp_dir().join(format!("fr3d-stopped-maps-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("setup-log.txt");
        let mut cx = Ctx { st: &st, cancel: &cancel, repaint: &repaint, log: Some(File::create(&path).unwrap()), began: std::time::Instant::now(), stop: None, stopped: Vec::new() };
        let mut cmd = crate::system::hidden("cmd");
        cmd.args(["/C", "echo == import_letsgo_field.py & echo STOPPED MAP route12: step wet rules: ValueError: a crown & echo STOPPED MAP route12: step wet rules: ValueError: a crown & echo STOPPED MAP Room_B: step rooms: SystemExit: rooms: Room_B & exit 3"]);
        run_tool_with(&mut cmd, &mut cx, false, |_, _| {}).expect("the other maps were made: Setup goes on");
        assert_eq!(cx.stopped, vec![("route12".to_string(), "wet rules".to_string()), ("Room_B".to_string(), "rooms".to_string())]);
        assert!(cx.stop.is_none());
        assert_eq!(stopped_of("letsgo_scenery", &cx.stopped), vec!["route12".to_string()]);
        assert_eq!(stopped_of("letsgo_rooms", &cx.stopped), vec!["Room_B".to_string()]);
        assert!(stopped_of("letsgo_people", &cx.stopped).is_empty());
        let mut none = crate::system::hidden("cmd");
        none.args(["/C", "echo == import_letsgo_field.py & echo boom & exit 3"]);
        assert_eq!(run_tool_with(&mut none, &mut cx, false, |_, _| {}).unwrap_err(), "helper exit code 3", "exit 3 with no map named is a failure");
        assert!(cx.stopped.is_empty());
        let mut other = crate::system::hidden("cmd");
        other.args(["/C", "echo STOPPED MAP route12: step wet rules: x & exit 1"]);
        assert_eq!(run_tool_with(&mut other, &mut cx, false, |_, _| {}).unwrap_err(), "helper exit code 1");
        drop(cx);
        let log = std::fs::read_to_string(&path).unwrap();
        let _ = std::fs::remove_dir_all(&dir);
        assert!(log.contains("STOPPED MAP route12: step wet rules: ValueError: a crown") && log.contains("2 map(s) not whole"), "{log}");
    }

    /// Proposal 8 (the coordinator's C): Brilliant Diamond is not made again because Let's Go's Pokémon were; its sizes and strides are written again
    /// from the models it already has, only when Let's Go's were made and its own were not and the game holds some.
    #[test]
    fn a_row_that_names_numbers_makes_setup_refresh_the_made_models_and_run_no_import() {
        let w = |l: &[&str]| Some(l.iter().map(|x| x.to_string()).collect::<Vec<_>>());
        let s = super::bd_step(w(&["numbers"]), false);
        assert!(s.refresh && !s.import && s.kinds == Some(vec![]), "the refresh alone: no kind made again, the importer never runs");
        let s = super::bd_step(w(&["282", "351", "numbers"]), false);
        assert!(s.refresh && s.import && s.kinds == w(&["282", "351"]), "kinds beside it are made, then the refresh");
        // Moves alone: the importer runs for them and no kind; with kinds or numbers beside them the kinds' run makes the moves anyway.
        let s = super::bd_step(w(&["moves"]), false);
        assert_eq!((s.kinds, s.import, s.refresh), (w(&["moves"]), true, false));
        let s = super::bd_step(w(&["282", "moves"]), false);
        assert_eq!(s.kinds, w(&["282"]));
        let s = super::bd_step(w(&["282"]), false);
        assert!(!s.refresh && s.import);
        let s = super::bd_step(Some(vec![]), false);
        assert!(!s.refresh && !s.import, "the none row: nothing at all");
        let s = super::bd_step(None, false);
        assert!(!s.refresh && s.import && s.kinds.is_none(), "the whole group");
        assert!(!super::bd_step(None, true).import, "no group: nothing");
    }

    #[test]
    fn brilliant_diamonds_numbers_are_refreshed_only_when_lets_gos_pokemon_were_made_and_its_own_were_not() {
        let dir = std::env::temp_dir().join(format!("fr3d-bd-refresh-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        assert!(!super::bd_numbers_need_refresh(true, false, &dir), "no models list: nothing to refresh");
        std::fs::create_dir_all(dir.join("assets/models")).unwrap();
        std::fs::write(dir.join("assets/models/slice-models.json"), r#"[{"key":"pikachu","source":"letsgo"}]"#).unwrap();
        assert!(!super::bd_numbers_need_refresh(true, false, &dir), "only Let's Go's models: nothing of Brilliant Diamond's");
        std::fs::write(dir.join("assets/models/slice-models.json"), r#"[{"key":"pikachu"},{"key":"chikorita","source":"bdsp","bd_key":"bd0152"},{"key":"ball_safari","source":"bdsp"}]"#).unwrap();
        assert!(super::bd_numbers_need_refresh(true, false, &dir));
        assert!(!super::bd_numbers_need_refresh(false, false, &dir), "Let's Go's Pokémon not made: the numbers stand");
        assert!(!super::bd_numbers_need_refresh(true, true, &dir), "Brilliant Diamond made again: its numbers are new");
        std::fs::write(dir.join("assets/models/slice-models.json"), b"[").unwrap();
        assert!(!super::bd_numbers_need_refresh(true, false, &dir), "a list that cannot be read: left as it is");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// SETUP-BY-AREA: an update whose rows name areas runs the field importer for exactly those maps and nothing else of the scenery.
    #[test]
    fn an_update_re_imports_exactly_the_areas_its_rows_name() {
        let table = crate::notes::recipes();
        let group = |name: &str, areas: Option<Vec<&str>>| {
            let mut r = table.iter().find(|r| r.group == name).unwrap().clone();
            r.areas = areas.map(|a| a.into_iter().map(String::from).collect());
            r
        };
        // The scenery for two maps, with the people it pulls in (whole) and the rooms (whole).
        let some = [group("letsgo_scenery", Some(vec!["pewter", "route24"])), group("letsgo_people", None), group("letsgo_rooms", None)];
        let plan = super::letsgo_plan(&some);
        assert_eq!((plan.field_maps.as_deref(), plan.rooms.as_deref()), (Some("pewter,route24"), None), "the rooms whole");
        assert_eq!(plan.scripts, ["import_letsgo_field.py", "import_letsgo_rooms.py", "import_letsgo_trainers.py"], "the field script alone of the scenery's four");
        // The scenery whole: all four of its scripts and no map list.
        let whole = [group("letsgo_scenery", None)];
        let plan = super::letsgo_plan(&whole);
        assert_eq!(plan.field_maps, None);
        assert_eq!(plan.scripts, ["import_letsgo_field.py", "import_letsgo_kit.py", "import_letsgo_battle.py", "import_letsgo_spawns.py"]);
        // setup-remake-named: a row that names a stage beside maps runs that stage whole and the maps by area; a stage alone runs no field script and empties no map.
        let plan = super::letsgo_plan(&[group("letsgo_scenery", Some(vec!["battle", "pewter", "route24"]))]);
        assert_eq!((plan.field_maps.as_deref(), plan.scripts.clone()), (Some("pewter,route24"), vec!["import_letsgo_field.py", "import_letsgo_battle.py"]));
        let plan = super::letsgo_plan(&[group("letsgo_scenery", Some(vec!["battle"]))]);
        assert_eq!((plan.field_maps.as_deref(), plan.scripts.clone()), (None, vec!["import_letsgo_battle.py"]), "a stage alone: no field script");
        assert!(!super::clears_whole_scenery(true, plan.field_maps.as_deref(), &plan.scripts), "and the maps are not emptied for it");
        assert!(super::clears_whole_scenery(true, None, &super::letsgo_plan(&[group("letsgo_scenery", None)]).scripts), "the whole scenery still empties them");
        // No scenery in the plan: no map list, the scripts of the groups made.
        let plan = super::letsgo_plan(&[group("letsgo_rooms", None)]);
        assert_eq!(plan, super::LetsGoPlan { scripts: vec!["import_letsgo_rooms.py"], field_maps: None, rooms: None, keyed_maps: None });
        // D-1108: the rooms for two rooms, with the scenery for one map: each list goes to its own importer.
        let plan = super::letsgo_plan(&[group("letsgo_scenery", Some(vec!["pewter"])), group("letsgo_rooms", Some(vec!["SSAnne_2F_Corridor", "SilphCo_3F"]))]);
        assert_eq!((plan.field_maps.as_deref(), plan.rooms.as_deref()), (Some("pewter"), Some("SSAnne_2F_Corridor,SilphCo_3F")));
        assert_eq!(plan.scripts, ["import_letsgo_field.py", "import_letsgo_rooms.py"]);
    }

    /// SETUP-BY-AREA: the work copy of an update that names maps keeps every other map's files (only the field importer clears the maps it
    /// makes); a whole scenery empties the folder but not the rooms'. Runs the real `letsgo_plan` and `clear_made` on a folder of files.
    #[test]
    fn an_update_by_area_keeps_the_other_maps_files_and_a_whole_scenery_clears_them() {
        let table = crate::notes::recipes();
        let group = |name: &str, areas: Option<Vec<&str>>| {
            let mut r = table.iter().find(|r| r.group == name).unwrap().clone();
            r.areas = areas.map(|a| a.into_iter().map(String::from).collect());
            r
        };
        let dir = std::env::temp_dir().join(format!("fr3d-clear-by-area-{}", std::process::id()));
        let letsgo = dir.join("letsgo");
        let fill = || {
            std::fs::create_dir_all(letsgo.join("rooms")).unwrap();
            std::fs::write(letsgo.join("route3_1.glb"), b"route3").unwrap();
            std::fs::write(letsgo.join("rooms").join("a.json"), b"room").unwrap();
        };
        let present = || (letsgo.join("route3_1.glb").is_file(), letsgo.join("rooms").join("a.json").is_file());
        fill();
        let plan = super::letsgo_plan(&[group("letsgo_scenery", Some(vec!["pewter", "route24"]))]);
        super::clear_made(&letsgo, super::clears_whole_scenery(true, plan.field_maps.as_deref(), &plan.scripts), false).unwrap();
        assert_eq!(present(), (true, true), "an update of two maps empties nothing: the importer clears those maps itself");
        // D-1108: an update of two rooms empties no room either (import_letsgo's own rule: rooms made, and made whole).
        let plan = super::letsgo_plan(&[group("letsgo_rooms", Some(vec!["SSAnne_2F_Corridor", "SilphCo_3F"]))]);
        super::clear_made(&letsgo, false, plan.rooms.is_none()).unwrap();
        assert_eq!(present(), (true, true), "an update of two rooms empties nothing: the rooms importer clears those rooms itself");
        let plan = super::letsgo_plan(&[group("letsgo_rooms", None)]);
        super::clear_made(&letsgo, false, plan.rooms.is_none()).unwrap();
        assert_eq!(present(), (true, false), "the rooms whole empty the rooms' folder");
        fill();
        let plan = super::letsgo_plan(&[group("letsgo_scenery", None)]);
        super::clear_made(&letsgo, super::clears_whole_scenery(true, plan.field_maps.as_deref(), &plan.scripts), false).unwrap();
        assert_eq!(present(), (false, true), "a whole scenery empties its files and leaves the rooms'");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// The command Setup builds, read back with `get_envs`: a whole import removes the variable from the child whatever the environment
    /// holds (the removal is unconditional, so the test needs no value in its own environment and shares no state), an update of named
    /// areas passes exactly those maps.
    #[test]
    fn the_importer_command_carries_the_areas_of_an_update_and_removes_a_stray_variable_from_a_whole_import() {
        let env = |cmd: &std::process::Command, name: &str| cmd.get_envs().find(|(k, _)| *k == name).map(|(_, v)| v.map(|v| v.to_string_lossy().into_owned()));
        let env_of = |cmd: &std::process::Command| env(cmd, "FR3D_LETSGO_FIELD_MAPS");
        let rooms_of = |cmd: &std::process::Command| env(cmd, "FR3D_LETSGO_ROOMS");
        let plan = |field_maps: Option<&str>, rooms: Option<&str>| super::LetsGoPlan { scripts: vec![], field_maps: field_maps.map(String::from), rooms: rooms.map(String::from), keyed_maps: None };
        let work = Path::new("work");
        let romfs = Path::new("romfs");
        let all = &LETSGO_SCRIPTS[..];
        let whole = super::letsgo_import_cmd(work, romfs, all, true, &plan(None, None));
        assert_eq!((env_of(&whole), rooms_of(&whole)), (Some(None), Some(None)), "a whole import removes both variables from the child's environment");
        let some = super::letsgo_import_cmd(work, romfs, &["import_letsgo_field.py"], false, &plan(Some("pewter,route24"), None));
        assert_eq!(env_of(&some), Some(Some("pewter,route24".to_string())), "an update of named areas passes exactly those maps");
        assert_eq!(rooms_of(&some), Some(None), "and no rooms");
        let other = super::letsgo_import_cmd(work, romfs, &["import_letsgo_rooms.py"], false, &plan(None, None));
        assert_eq!(env_of(&other), Some(None), "an update of other groups removes it too");
        let rooms = super::letsgo_import_cmd(work, romfs, &["import_letsgo_rooms.py"], false, &plan(None, Some("SSAnne_2F_Corridor,SilphCo_3F")));
        assert_eq!(rooms_of(&rooms), Some(Some("SSAnne_2F_Corridor,SilphCo_3F".to_string())), "D-1108: an update of named rooms passes exactly those rooms");
        // SETUP-MAP-CACHE: the maps named only by keyed rows are passed too, and removed from every other run.
        let keyed_of = |cmd: &std::process::Command| env(cmd, "FR3D_LETSGO_KEYED_MAPS");
        let with_keys = super::LetsGoPlan { scripts: vec![], field_maps: Some("pewter,route24".into()), rooms: None, keyed_maps: Some("route24".into()) };
        let keyed = super::letsgo_import_cmd(work, romfs, &["import_letsgo_field.py"], false, &with_keys);
        assert_eq!(keyed_of(&keyed), Some(Some("route24".to_string())), "the keyed maps of an update are passed");
        assert_eq!(keyed_of(&some), Some(None), "an update with no keyed rows removes the variable");
        assert_eq!(keyed_of(&whole), Some(None), "a whole import removes it too");
    }

    /// SETUP-MAP-CACHE: the maps passed as keyed are the ones every named row wrote keyed; a map a row that is not keyed names is a floor.
    #[test]
    fn the_scenery_plan_passes_the_maps_only_keyed_rows_name() {
        let row = |id: &str, areas: &[&str], keyed: bool| crate::notes::Row { id: id.into(), was: None, areas: areas.iter().map(|a| a.to_string()).collect(), changes: None, gains: None, keyed };
        let mut scenery = crate::notes::Recipe { group: "letsgo_scenery".into(), folder: String::new(), from: String::new(), recipe: 1, stages: vec![], needs: vec![], rows: vec![
            row("old", &["pewter", "route24"], false), row("new", &["route24", "cerulean"], true)], areas: Some(vec!["cerulean".into(), "pewter".into(), "route24".into()]), keyed_areas: vec!["cerulean".into()] };
        assert_eq!(super::letsgo_plan(&[scenery.clone()]).keyed_maps.as_deref(), Some("cerulean"), "route24 is named by an old row too: a floor");
        scenery.keyed_areas.clear();
        // With a stage a row names beside the maps: the stage runs whole, the maps by area, and only a map (never the stage name) goes to the key.
        scenery.stages = [0, 1, 3, 4].iter().map(|i| super::LETSGO_SCRIPTS[*i].to_string()).collect();
        scenery.areas = Some(vec!["battle".into(), "cerulean".into(), "pewter".into()]);
        scenery.keyed_areas = vec!["battle".into(), "cerulean".into()];
        let plan = super::letsgo_plan(&[scenery.clone()]);
        assert_eq!((plan.field_maps.as_deref(), plan.keyed_maps.as_deref(), plan.scripts.clone()), (Some("cerulean,pewter"), Some("cerulean"), vec!["import_letsgo_field.py", "import_letsgo_battle.py"]));
        scenery.areas = Some(vec!["battle".into()]);
        scenery.keyed_areas = vec!["battle".into()];
        let plan = super::letsgo_plan(&[scenery.clone()]);
        assert_eq!((plan.field_maps, plan.keyed_maps, plan.scripts), (None, None, vec!["import_letsgo_battle.py"]), "a stage alone: no maps, no key");
        scenery.keyed_areas.clear();
        assert_eq!(super::letsgo_plan(&[scenery.clone()]).keyed_maps, None, "no keyed map: nothing is passed");
    }

    #[test]
    fn lets_go_build_stage_is_read_from_the_importer_output() {
        let all = &super::LETSGO_SCRIPTS[..];
        assert_eq!(letsgo_stage("", all), None);
        assert_eq!(letsgo_stage("model manifest: 16 keys\n== import_letsgo_field.py C:/romfs out\nPAL...\n", all), Some((1, "scenery")));
        let later = "== import_letsgo_field.py r o\n...\n== import_letsgo_field.py took 9 s\n== import_letsgo_kit.py r o\n== import_letsgo_kit.py took 1 s\n== import_letsgo_rooms.py r o\n== import_letsgo_rooms.py took 5 s\n== import_letsgo_battle.py r o\nbattle ok\n";
        assert_eq!(letsgo_stage(later, all), Some((4, "battle arenas")));
        // Stages that run at once: the first that has begun and not ended is shown, whatever began after it.
        let together = "== import_letsgo_field.py r o\n== import_letsgo_rooms.py r o\n== import_letsgo_effects.py r o\n== import_letsgo_rooms.py took 40 s\nrooms: x (3 of 9)\n";
        assert_eq!(letsgo_stage(together, all), Some((1, "scenery")));
        let after = format!("{together}== import_letsgo_field.py took 800 s\n== import_letsgo_kit.py r o\n== import_letsgo_kit.py took 1 s\n== import_letsgo_trainers.py r o\n");
        assert_eq!(letsgo_stage(&after, all), Some((6, "people")), "the scenery has ended: of the people and the move effects, still running, the people come first");
        assert_eq!(letsgo_stage("== import_letsgo_pokemon.py r\n", all), Some((7, "Pokémon")));
        assert_eq!(letsgo_stage("== import_letsgo_rooms.py r o\n", all), Some((3, "rooms")));
        assert_eq!(letsgo_stage("== import_letsgo_effects.py r o\n", all), Some((8, "move effects and sounds")));
        // The last stage's own "took" line is still that stage.
        assert_eq!(letsgo_stage("== import_letsgo_pokemon.py r\n== import_letsgo_pokemon.py took 150 s\n", all), Some((7, "Pokémon")));
        // D-424: when only some groups are made, a stage is counted among the scripts that run.
        let some = ["import_letsgo_rooms.py", "import_letsgo_pokemon.py"];
        assert_eq!(letsgo_stage("== import_letsgo_rooms.py r o\n", &some), Some((1, "rooms")));
        assert_eq!(letsgo_stage("== import_letsgo_rooms.py r o\n== import_letsgo_rooms.py took 9 s\n== import_letsgo_pokemon.py r\n", &some), Some((2, "Pokémon")));
        assert_eq!(letsgo_stage("== import_letsgo_field.py r o\n", &some), None, "a script that is not run is not a stage");
    }

    /// D-424: before some of the groups are made over a copy of the game's folder, what those groups own is emptied.
    #[test]
    fn what_a_group_makes_starts_empty() {
        let root = std::env::temp_dir().join("fr3d-setup-test").join(format!("clear-{}", std::process::id()));
        let fill = || {
            let _ = std::fs::remove_dir_all(&root);
            for f in ["rooms/old_piece.glb", "rooms/import.json", "kit/tree.glb", "battle/stage.glb", "scenery.json", "import.json"] {
                std::fs::create_dir_all(root.join(f).parent().unwrap()).unwrap();
                std::fs::write(root.join(f), b"x").unwrap();
            }
        };
        let left = || {
            let mut names: Vec<String> = std::fs::read_dir(&root).unwrap().flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect();
            names.sort();
            names
        };
        fill();
        super::clear_made(&root, false, true).unwrap();
        assert_eq!(left(), ["battle", "import.json", "kit", "scenery.json"], "the rooms alone: the scenery stays");
        fill();
        super::clear_made(&root, true, false).unwrap();
        assert_eq!(left(), ["rooms"], "the scenery alone: the rooms stay, with their note");
        assert!(root.join("rooms/import.json").is_file());
        fill();
        super::clear_made(&root, false, false).unwrap();
        assert_eq!(left().len(), 5, "neither: nothing is touched");
        super::clear_made(&root.join("not-there"), true, true).unwrap();
        let _ = std::fs::remove_dir_all(&root);
    }

    /// The scripts' order here is import_all.py's own: Setup counts stages by it and asks for them by name.
    #[test]
    fn the_stage_table_is_the_importers_own() {
        let py = include_str!("../../rust-prototype/tools/letsgo/import_all.py");
        let table = &py[py.find("STAGES = [").expect("import_all.py's STAGES table")..];
        let table = &table[..table.find("\n]").expect("the table's end")];
        let theirs: Vec<&str> = table.lines().filter_map(|l| l.trim().strip_prefix("('")?.split('\'').next()).collect();
        assert_eq!(theirs, super::LETSGO_SCRIPTS);
    }

    /// C11 12-21 (an update that waited with no line in its log): every step before the log is recreated says so in the log first, in order; an install folder that is already ours has
    /// its log before the first step, a new folder gets the lines at the head of the log it makes once its checks pass.
    #[test]
    fn each_step_before_the_log_is_recreated_has_its_line_in_the_log() {
        let st: super::Shared = Default::default();
        let cancel = std::sync::atomic::AtomicBool::new(false);
        let repaint = || {};
        let steps = ["checking the install folder", "checking that the game's exe is not running", "checking that the folder holds only this game's or Setup's files", "making the install folder if it is not there"];
        for (name, ours) in [("ours", true), ("fresh", false)] {
            let dir = std::env::temp_dir().join("fr3d-setup-test").join(format!("prepare-{name}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&dir);
            if ours {
                std::fs::create_dir_all(&dir).unwrap();
                std::fs::write(dir.join(super::GAME_EXE), b"exe").unwrap();
                std::fs::write(dir.join("setup-log.txt"), "the older log").unwrap();
            }
            let mut cx = super::Ctx { st: &st, cancel: &cancel, repaint: &repaint, log: None, began: std::time::Instant::now(), stop: None, stopped: Vec::new() };
            super::prepare_folder(&dir, &mut cx, 2, std::time::Duration::from_millis(5)).unwrap();
            drop(cx);
            let log = std::fs::read_to_string(dir.join("setup-log.txt")).unwrap();
            let mut at = 0;
            for step in steps {
                let found = log[at..].find(step).unwrap_or_else(|| panic!("{name}: no line '{step}' (in order) in the log: {log}"));
                at += found + step.len();
            }
            let _ = std::fs::remove_dir_all(&dir);
        }
    }

    /// The check of the game's exe tries again and says what the system answered each time instead of waiting silently; a held exe ends as "running" after the last try.
    #[test]
    fn a_held_game_exe_is_tried_again_with_a_line_each_time_and_then_reported() {
        use std::os::windows::fs::OpenOptionsExt;
        let st: super::Shared = Default::default();
        let cancel = std::sync::atomic::AtomicBool::new(false);
        let repaint = || {};
        let dir = std::env::temp_dir().join("fr3d-setup-test").join(format!("held-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let exe = dir.join(super::GAME_EXE);
        std::fs::write(&exe, b"exe").unwrap();
        let _holder = std::fs::OpenOptions::new().read(true).write(true).share_mode(0).open(&exe).unwrap();
        let mut cx = super::Ctx { st: &st, cancel: &cancel, repaint: &repaint, log: None, began: std::time::Instant::now(), stop: None, stopped: Vec::new() };
        let err = super::prepare_folder(&dir, &mut cx, 3, std::time::Duration::from_millis(5)).unwrap_err();
        drop(cx);
        assert!(err.contains("is running"), "{err}");
        let log = std::fs::read_to_string(dir.join("setup-log.txt")).unwrap();
        assert!(log.contains("trying again (try 1 of 3)") && log.contains("trying again (try 2 of 3)"), "a line for each try: {log}");
        assert!(log.contains("still cannot be opened for writing after 3 tries"), "{log}");
        drop(_holder);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A scanner holds the marker for a moment as Setup ends: it is still removed, not left to say "being updated" for an hour.
    #[test]
    fn a_marker_held_for_a_moment_is_removed_all_the_same() {
        use std::os::windows::fs::OpenOptionsExt;
        let dir = std::env::temp_dir().join(format!("fr3d-marker-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let marker = Updating::begin(&dir).unwrap();
        let path = dir.join(system::UPDATING);
        let held = std::fs::OpenOptions::new().read(true).share_mode(1).open(&path).unwrap();      // read shared only: no delete while it is open
        let free = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(600));
            drop(held);
        });
        drop(marker);
        free.join().unwrap();
        assert!(!path.exists(), "the marker stayed behind");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A file that never delivers is waited for, named, and ended by Stop with the message; nothing ends it before.
    #[test]
    fn a_file_that_never_delivers_ends_on_stop_with_the_message() {
        let st: Shared = Arc::new(Mutex::new(Status::default()));
        let cancel = AtomicBool::new(false);
        let repaint = || {};
        let mut cx = Ctx { st: &st, cancel: &cancel, repaint: &repaint, log: None, began: std::time::Instant::now(), stop: None, stopped: Vec::new() };
        let (release, never) = std::sync::mpsc::channel::<()>();
        let read = crate::watched::Watched::start(move |_| never.recv().is_ok());
        let st2 = st.clone();
        let player = std::thread::spawn(move || {
            let began = std::time::Instant::now();
            while began.elapsed() < Duration::from_secs(3) && !st2.lock().unwrap().activity.starts_with("Waiting for gone.nsp") {
                std::thread::sleep(Duration::from_millis(20));
            }
            let seen = st2.lock().unwrap().clone();
            st2.lock().unwrap().skip = true;
            std::thread::sleep(Duration::from_secs(3));
            drop(release);      // the read is let go only long after Stop, so a Stop that is not heard fails the test instead of hanging it
            seen
        });
        let began = std::time::Instant::now();
        let out = follow(&mut cx, "gone.nsp", read, Duration::from_millis(300));
        assert!(began.elapsed() < Duration::from_secs(3), "Stop ends it at once: {:?}", began.elapsed());
        let seen = player.join().unwrap();
        assert!(seen.reading && seen.activity.starts_with("Waiting for gone.nsp") && seen.activity.ends_with("Stop goes on without it."), "{}", seen.activity);
        assert!(out.clone().is_err_and(|e| e.starts_with("Setup went on without gone.nsp")), "{out:?}");
        assert!(!st.lock().unwrap().reading && !cancel.load(Ordering::Relaxed), "the rest of the run is not cancelled");
    }

    /// BL-3107: the marker is in the folder while the work runs and gone once it ends (after a panic too: see
    /// a_panic_in_the_work_finishes_the_job_with_a_message); it holds the time it began; it is one of setup's files.
    #[test]
    fn the_updating_marker_lasts_as_long_as_the_work() {
        let dir = std::env::temp_dir().join("fr3d-setup-test").join(format!("marker-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let marker = dir.join(system::UPDATING);
        {
            let guard = Updating::begin(&dir).expect("written");
            let at: u64 = std::fs::read_to_string(&marker).unwrap().trim().parse().unwrap();
            let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs();
            assert!(now.abs_diff(at) < 5, "the time it began");
            drop(guard);
        }
        assert!(!marker.exists(), "removed when the work ends");
        assert!(system::is_setup_file(system::UPDATING));
        assert!(system::is_setup_file(crate::romfs_cache::FOLDER), "uninstall takes the kept unpacked files with the rest");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// `--no-shortcuts` leaves every shortcut as it is (the automatic update deleted the player's Start menu and Desktop shortcuts on
    /// 12-10); an unticked box in the window removes Setup's own; a ticked box makes it.
    #[test]
    fn no_shortcuts_flag_leaves_them_alone_and_an_unticked_box_removes_ours() {
        // the flag: wanted or not, nothing is made and nothing is removed
        assert_eq!(shortcut_action(true, false), ShortcutAction::Leave);
        assert_eq!(shortcut_action(true, true), ShortcutAction::Leave);
        // no flag: an unticked box removes Setup's own, a ticked one makes it
        assert_eq!(shortcut_action(false, false), ShortcutAction::RemoveOurs);
        assert_eq!(shortcut_action(false, true), ShortcutAction::Make);
    }

    /// The real shortcut step (`apply_shortcuts`, the one `finish_install` runs) on throwaway Start menu and Desktop folders:
    /// with `--no-shortcuts` a shortcut Setup made earlier and one of another copy both stay and none is added; without the flag
    /// an unticked box removes only the one that points into this install, and a ticked box makes it.
    #[test]
    fn the_shortcut_step_with_the_flag_touches_nothing_and_without_it_follows_the_boxes() {
        let guard = crate::testdir::TestDir::new("shortcuts");
        let dir = guard.path().join("game");
        let other = guard.path().join("game 2");
        let start = guard.path().join("start");
        let desk = guard.path().join("desk");
        for d in [&dir, &other, &start, &desk] {
            std::fs::create_dir_all(d).unwrap();
        }
        let source = Source::locate(Some(guard.path().join("none.zip"))).unwrap();
        let plan = |leave: bool, start_menu: bool, desktop: bool| Plan { dir: dir.clone(), start_menu, desktop, leave_shortcuts: leave, register: false, registry: system::Registry::real(), rom: None, letsgo: None, bdsp: None, again: Default::default(), fullscreen: None, source: source.clone(), not_added_again: Vec::new() };
        let ours_start = start.join(format!("{APP_NAME}.lnk"));
        let ours_desk = desk.join(format!("{APP_NAME}.lnk"));
        let theirs = start.join(format!("{APP_NAME} Setup.lnk"));
        let icon = dir.join(ICON_FILE);
        // A shortcut's target must exist for the link to be written: the game's exe, and the other copy's Setup.
        std::fs::write(dir.join(GAME_EXE), b"x").unwrap();
        std::fs::write(other.join(SETUP_EXE), b"x").unwrap();
        system::shortcut(&ours_start, &dir.join(GAME_EXE), "", &icon, "Play").unwrap();
        system::shortcut(&ours_desk, &dir.join(GAME_EXE), "", &icon, "Play").unwrap();
        system::shortcut(&theirs, &other.join(SETUP_EXE), "", &other.join(ICON_FILE), "Setup").unwrap();
        // the flag: nothing made, nothing removed, nothing rewritten, whatever the boxes say. The Desktop one is missing, so a ticked box
        // that made it would show; the two that exist keep their exact bytes.
        let (start_bytes, theirs_bytes) = (std::fs::read(&ours_start).unwrap(), std::fs::read(&theirs).unwrap());
        std::fs::remove_file(&ours_desk).unwrap();
        for (sm, dk) in [(false, false), (true, true)] {
            apply_shortcuts(&plan(true, sm, dk), Some(&start), Some(&desk)).unwrap();
            assert!(!ours_desk.exists(), "--no-shortcuts boxes {sm}/{dk}: no shortcut is added");
            assert_eq!(std::fs::read(&ours_start).unwrap(), start_bytes, "--no-shortcuts boxes {sm}/{dk}: ours is left as it was");
            assert_eq!(std::fs::read(&theirs).unwrap(), theirs_bytes, "--no-shortcuts boxes {sm}/{dk}: another copy's is left as it was");
        }
        system::shortcut(&ours_desk, &dir.join(GAME_EXE), "", &icon, "Play").unwrap();
        // no flag, both boxes unticked: ours go, another copy's stays
        apply_shortcuts(&plan(false, false, false), Some(&start), Some(&desk)).unwrap();
        assert!(!ours_start.exists() && !ours_desk.exists(), "an unticked box removes ours");
        assert!(theirs.exists(), "a shortcut of another copy stays");
        // no flag, only the Start menu ticked: that one is made, the Desktop one is not
        apply_shortcuts(&plan(false, true, false), Some(&start), Some(&desk)).unwrap();
        assert!(ours_start.exists() && system::shortcut_points_into(&ours_start, &dir), "a ticked box makes ours, and it points into this install");
        assert!(!ours_desk.exists(), "an unticked box has none");
    }

    #[test]
    fn a_panic_in_the_work_finishes_the_job_with_a_message() {
        // BL-2936: the job used to stay unfinished for ever, and a window-less run waited at no CPU.
        let dir = std::env::temp_dir().join("fr3d-setup-test").join("panic-test");
        let source = Source::locate(Some(dir.join("none.zip"))).unwrap();
        let plan = Plan { dir, start_menu: false, desktop: false, leave_shortcuts: false, register: true, registry: system::Registry::for_test("panic-test"), rom: None, letsgo: None, bdsp: None, again: Default::default(), fullscreen: None, source, not_added_again: Vec::new() };
        let job = start(plan, || {});
        let t0 = std::time::Instant::now();
        while !job.status.lock().unwrap_or_else(std::sync::PoisonError::into_inner).finished {
            assert!(t0.elapsed() < Duration::from_secs(10), "the job never finished");
            std::thread::sleep(Duration::from_millis(20));
        }
        let s = job.status.lock().unwrap();
        assert_eq!(s.parts[0].state, State::Failed);
        assert!(s.parts[0].message.starts_with("Setup stopped unexpectedly."), "{}", s.parts[0].message);
        assert!(s.parts[1..].iter().all(|p| p.state == State::Failed && p.message.starts_with("Skipped")));
        assert!(!std::env::temp_dir().join("fr3d-setup-test").join("panic-test").join(system::UPDATING).exists(), "BL-3107: no marker after a panic");
    }

    /// Deletes the throwaway key when the test ends, pass or fail.
    struct TestKey(system::Registry);
    impl Drop for TestKey {
        fn drop(&mut self) {
            self.0.delete();
        }
    }

    /// `--no-register`: Setup's own last step (`finish_install`) writes the Add/Remove Programs entry only when the plan registers.
    /// The key is a throwaway one of this test (`Registry::named`, under Software\FR3DSetupTest-<name>), never the player's Uninstall key.
    #[test]
    fn a_run_with_no_register_writes_no_uninstall_entry_and_one_without_the_flag_writes_it() {
        use std::io::Write;
        let guard = crate::testdir::TestDir::new("register");
        let dir = guard.path().join("game");
        std::fs::create_dir_all(&dir).unwrap();
        let zip_path = guard.path().join("payload.zip");
        {
            let mut w = zip::ZipWriter::new(File::create(&zip_path).unwrap());
            for (name, text) in [("version.txt", "9.9.9"), ("made.txt", "1234")] {
                w.start_file(name, zip::write::SimpleFileOptions::default()).unwrap();
                w.write_all(text.as_bytes()).unwrap();
            }
            w.finish().unwrap();
        }
        let key = TestKey(system::Registry::named(&format!("noreg-{}", std::process::id())).unwrap());
        assert!(!key.0.exists(), "the run's own key starts absent");
        // The player's own entry, read before and after: a run with its own key (--register-as) never touches it.
        let players = system::Registry::real().snapshot();
        let source = Source::locate(Some(zip_path)).unwrap();
        let plan = |register: bool| Plan { dir: dir.clone(), start_menu: false, desktop: false, leave_shortcuts: false, register, registry: key.0.clone(), rom: None, letsgo: None, bdsp: None, again: Default::default(), fullscreen: None, source: source.clone(), not_added_again: Vec::new() };
        let st: Shared = Default::default();
        let cancel = AtomicBool::new(false);
        let repaint = || {};
        let mut cx = Ctx { st: &st, cancel: &cancel, repaint: &repaint, log: None, began: std::time::Instant::now(), stop: None, stopped: Vec::new() };
        finish_install(&plan(false), &mut cx).unwrap();
        assert!(!key.0.exists(), "--no-register: nothing is written");
        finish_install(&plan(true), &mut cx).unwrap();
        assert!(key.0.exists(), "without --no-register the entry is written, under the run's own key");
        assert_eq!(system::Registry::real().snapshot(), players, "a run with its own key leaves the player's Uninstall entry as it was");
    }

    /// setup-map-count: the line sequence of a whole run's scenery stage (a short cut of a real log, no paths): the maps, lines with no count, the
    /// water pass counting from 1 again, the walls pass. The stage's fraction never falls and ends at the stage's end.
    #[test]
    fn the_scenery_bar_never_falls_through_a_whole_run_of_lines() {
        let lines = [
            "== import_letsgo_field.py",
            "field: the released areas (0 of 6)",
            "field: the released maps are copied from the cache (key 490b79057256), not made again",
            "field: walls pallet (1 of 2)",
            "field: walls route1 (2 of 2)",
            "field: viridian (1 of 6)",
            "field memory: viridian 4000 bytes at most",
            "field: cerulean_cave_b1f: no Let's Go row: Let's Go redrew this floor",
            "field: route22 (2 of 6)",
            "field: route2 kept, nothing it reads changed (3 of 6)",
            "field: viridian_forest is made again: what it reads of route2 changed",
            "field: dotted_hole_1f (4 of 6)",
            "field: navel_rock_1f (5 of 6)",
            "field: ssanne_exterior (6 of 6)",
            "field: borders pallet (1 of 8)",
            "field: borders route1 (2 of 8)",
            "field: borders viridian_forest (8 of 8)",
            "field: wet rules pallet (1 of 8)",
            "field: wet rules pallet took 26.2 s",
            "field: wet rules route1 (2 of 8)",
            "field: wet rules route1 took 1.0 s",
            "field: wet rules viridian took 39.9 s",
            "field: wet rules viridian_forest (8 of 8)",
            "field: wet rules viridian_forest took 17.5 s",
            "field: walls pallet (1 of 8)",
            "field: walls route1 (2 of 8)",
            "field: walls viridian_forest (8 of 8)",
        ];
        let mut out = ToolOutput::default();
        let (mut last, mut seen_water, mut seen_walls, mut seen_borders) = (0.0f32, false, false, false);
        for l in lines {
            out.push(l.to_string());
            if let Some(p) = scenery_progress(&out.progress_text()) {
                let f = p.fraction();
                assert!(f >= last, "the bar fell from {last} to {f} at {l:?}");
                last = f;
                seen_water |= p.pass == SceneryPass::Water;
                seen_borders |= p.pass == SceneryPass::Borders;
                seen_walls |= p.pass == SceneryPass::Walls;
            }
        }
        assert!(seen_water && seen_walls && seen_borders);
        let end = scenery_progress(&out.progress_text()).unwrap();
        assert_eq!((end.pass, end.n, end.of), (SceneryPass::Walls, 8, 8));
        assert!(end.fraction() > SCENERY_MAPS_SHARE + SCENERY_BORDERS_SHARE + SCENERY_WATER_SHARE - 1e-4 && end.fraction() <= 1.0);
        assert_eq!(end.words(), "Walls: Viridian Forest, map 8 of 8");
        assert_eq!(area_words("seafoam_islands_b3f"), "Seafoam Islands B3F");
        assert_eq!(area_words("route22"), "Route 22");
        assert_eq!(area_words("mt_moon_1f"), "Mt Moon 1F");
        assert_eq!(area_words("route21_north"), "Route 21 North");
    }

    #[test]
    fn a_line_without_a_count_changes_neither_bar_nor_text() {
        let mut out = ToolOutput::default();
        for l in ["== import_letsgo_field.py", "field: route22 (3 of 40)"] {
            out.push(l.to_string());
        }
        let before = (out.progress_text(), scenery_progress(&out.progress_text()));
        for l in ["field: wet rules route22 took 26.2 s", "field: the released maps are copied from the cache (key ab), not made again", "field: route3 is made again: x", "field: walls pallet (1 of 2)"] {
            out.push(l.to_string());
        }
        assert_eq!((out.progress_text(), scenery_progress(&out.progress_text())), before);
        assert_eq!(before.1.unwrap().words(), "Scenery: Route 22, map 3 of 40");
    }

    #[test]
    fn the_passes_own_their_share_in_the_order_they_run() {
        let mk = |pass, n, of| SceneryProgress { pass, area: String::new(), n, of }.fraction();
        assert!(mk(SceneryPass::Maps, 156, 156) <= SCENERY_MAPS_SHARE);
        assert!((mk(SceneryPass::Borders, 1, 93) - SCENERY_MAPS_SHARE).abs() < 1e-6);
        assert!(mk(SceneryPass::Borders, 93, 93) <= SCENERY_MAPS_SHARE + SCENERY_BORDERS_SHARE);
        assert!((mk(SceneryPass::Water, 1, 158) - (SCENERY_MAPS_SHARE + SCENERY_BORDERS_SHARE)).abs() < 1e-6);
        assert!(mk(SceneryPass::Water, 158, 158) <= SCENERY_MAPS_SHARE + SCENERY_BORDERS_SHARE + SCENERY_WATER_SHARE);
        assert!((mk(SceneryPass::Walls, 1, 158) - (SCENERY_MAPS_SHARE + SCENERY_BORDERS_SHARE + SCENERY_WATER_SHARE)).abs() < 1e-6);
        assert!((SCENERY_MAPS_SHARE + SCENERY_BORDERS_SHARE + SCENERY_WATER_SHARE + SCENERY_WALLS_SHARE - 1.0).abs() < 1e-6);
    }

    #[test]
    fn the_field_line_is_read_for_the_part_text() {
        assert_eq!(field_progress("== import_letsgo_field.py\nfield: route22 (3 of 40)"), Some(("route22".to_string(), 3, 40)));
        assert_eq!(field_progress("field: the released areas (0 of 40)\nfield: cerulean (2 of 40)\nroute24: 1.0 s"), Some(("cerulean".to_string(), 2, 40)));
        assert_eq!(field_progress("== import_letsgo_field.py\nroute22: 1 s"), None);
        assert_eq!(field_progress("field: route22 (3 of 0)"), None);
        // The tool output keeps the last such line for the ticks, and nothing else but the stage lines.
        let mut out = ToolOutput::default();
        for l in ["== import_letsgo_field.py", "route22: noise", "field: route22 (1 of 2)", "field: route4 (2 of 2)", "more noise"] {
            out.push(l.to_string());
        }
        assert_eq!(field_progress(&out.progress_text()), Some(("route4".to_string(), 2, 2)));
        assert!(!out.progress_text().contains("noise"));
    }

    /// Runs `script` in PowerShell as Setup runs a helper, in a thread; the job is finished when it ends.
    // ---- BD beside Let's Go (BdBeside): stand-in helpers are PowerShell scripts; each writes its process id into a file of the test's own folder. ----

    fn ps(script: &str) -> std::process::Command {
        let mut cmd = system::hidden("powershell.exe");
        cmd.args(["-NoProfile", "-NonInteractive", "-Command", script]);
        cmd
    }

    fn alive(pid_file: &Path) -> bool {
        let Ok(pid) = std::fs::read_to_string(pid_file) else { return false };
        let out = std::process::Command::new("tasklist").args(["/FI", &format!("PID eq {}", pid.trim()), "/NH"]).output().unwrap();
        String::from_utf8_lossy(&out.stdout).contains(pid.trim())
    }

    /// A helper's own wait for another's file, in its script: what happens next is ordered by the file, never by how long PowerShell takes to start on a busy PC.
    /// Bounded (two minutes) so a helper that never gets the file ends and the test fails instead of hanging.
    fn awaits(file: &str) -> String {
        format!("for ($i = 0; $i -lt 1200 -and -not (Test-Path '{file}'); $i++) {{ Start-Sleep -Milliseconds 100 }}")
    }

    fn wait_for(file: &Path) {
        for _ in 0..1200 {
            if file.exists() {
                return;
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        panic!("{} never came", file.display());
    }

    fn with_cx<R>(cancel: &AtomicBool, f: impl FnOnce(&mut Ctx) -> R) -> R {
        let st: Shared = Default::default();
        let repaint = || {};
        let mut cx = Ctx { st: &st, cancel, repaint: &repaint, log: None, began: std::time::Instant::now(), stop: None, stopped: Vec::new() };
        f(&mut cx)
    }

    fn waiting(dir: &crate::testdir::TestDir, read: &str, build: &str, room: u64) -> BdBeside {
        std::fs::write(letsgo_runs_file(dir.path()), "").unwrap();
        BdBeside::Waiting { read: ps(read), build: ps(build), room, work: dir.path().to_path_buf() }
    }

    fn here(dir: &crate::testdir::TestDir) -> String {
        dir.path().to_string_lossy().replace('\'', "''")
    }

    /// The setup log says when each side's models began and ended, in minutes: what a real run is judged by (D-1466).
    #[test]
    fn the_log_says_when_each_sides_models_began_and_ended() {
        let dir = crate::testdir::TestDir::new("beside-clock");
        let log = dir.path().join("setup-log.txt");
        let main = "[Console]::Out.WriteLine('== import_letsgo_field.py'); Start-Sleep -Seconds 2";
        let cancel = AtomicBool::new(false);
        let st: Shared = Default::default();
        let repaint = || {};
        let mut cx = Ctx { st: &st, cancel: &cancel, repaint: &repaint, log: Some(File::create(&log).unwrap()), began: std::time::Instant::now(), stop: None, stopped: Vec::new() };
        let mut beside = waiting(&dir, "exit 0", "exit 0", 0);
        let made = models_clock(&mut cx, "Let's Go", |cx| run_tool_beside(&mut ps(main), cx, false, |_, _| {}, &mut beside));
        assert!(made.is_ok(), "{made:?}");
        assert_eq!(beside.finish(&mut cx), Some((true, Ok(()))));
        drop(cx);
        let log = std::fs::read_to_string(&log).unwrap();
        // (minutes to one place only: the stand-ins start real processes, which on a loaded PC pass 0.05 min)
        for line in ["models clock: Let's Go began", "models clock: Let's Go ended, 0.", "models clock: Brilliant Diamond began", "models clock: Brilliant Diamond ended, 0."] {
            assert_eq!(log.matches(line).count(), 1, "{line}: {log}");
        }
    }

    /// The models' run has begun while the importer still runs (the importer ends only once it has), and the part takes it up.
    #[test]
    fn the_models_are_made_while_the_importer_still_runs() {
        let dir = crate::testdir::TestDir::new("beside-order");
        let d = here(&dir);
        let main = format!("[Console]::Out.WriteLine('== import_letsgo_field.py'); {}; Set-Content '{d}\\main-ended' x", awaits(&format!("{d}\\build-started")));
        let read = format!("Set-Content '{d}\\read-ended' x");
        let build = format!("if (-not (Test-Path '{d}\\read-ended') -or (Test-Path '{d}\\main-ended')) {{ exit 9 }}; Set-Content '{d}\\build-started' x; {}; Set-Content '{d}\\build-ended' x", awaits(&format!("{d}\\main-ended")));
        let cancel = AtomicBool::new(false);
        with_cx(&cancel, |cx| {
            let mut beside = waiting(&dir, &read, &build, 0);
            assert!(!dir.path().join("read-ended").exists(), "nothing before the importer has begun");
            let out = run_tool_beside(&mut ps(&main), cx, false, |_, _| {}, &mut beside);
            assert!(out.is_ok(), "{out:?}");
            assert!(letsgo_runs_file(dir.path()).exists());
            assert_eq!(beside.finish(cx), Some((true, Ok(()))));
            assert!(dir.path().join("build-ended").exists());
            assert!(!letsgo_runs_file(dir.path()).exists(), "few models at once only while Let's Go runs");
            assert_eq!(beside.finish(cx), None, "taken up once");
        });
    }

    /// The reading fails: no models' run, the importer goes on, the cause is Brilliant Diamond's own.
    #[test]
    fn a_reading_that_fails_beside_makes_no_models() {
        let dir = crate::testdir::TestDir::new("beside-read-fails");
        let d = here(&dir);
        let main = "[Console]::Out.WriteLine('== import_letsgo_field.py'); Start-Sleep -Seconds 3";
        let read = "[Console]::Out.WriteLine('bdsp: the keys file does not fit this game'); exit 2";
        let build = format!("Set-Content '{d}\\build-started' x");
        let cancel = AtomicBool::new(false);
        with_cx(&cancel, |cx| {
            let mut beside = waiting(&dir, read, &build, 0);
            assert!(run_tool_beside(&mut ps(main), cx, false, |_, _| {}, &mut beside).is_ok());
            assert!(cx.stop.is_none(), "the importer's own stop is empty");
            assert!(matches!(beside.finish(cx), Some((false, Err(_)))));
            assert_eq!(cx.stop.as_ref().and_then(|s| s.cause.clone()).as_deref(), Some("bdsp: the keys file does not fit this game"));
            assert!(!dir.path().join("build-started").exists());
        });
    }

    #[test]
    fn a_models_run_that_fails_is_brilliant_diamonds_own_error() {
        let dir = crate::testdir::TestDir::new("beside-build-fails");
        let main = "[Console]::Out.WriteLine('== import_letsgo_field.py'); Start-Sleep -Seconds 3";
        let cancel = AtomicBool::new(false);
        with_cx(&cancel, |cx| {
            let mut beside = waiting(&dir, "exit 0", "[Console]::Out.WriteLine('bdsp: 1 kind failed'); exit 1", 0);
            assert!(run_tool_beside(&mut ps(main), cx, false, |_, _| {}, &mut beside).is_ok());
            assert!(matches!(beside.finish(cx), Some((true, Err(_)))));
            assert_eq!(cx.stop.as_ref().and_then(|s| s.cause.clone()).as_deref(), Some("bdsp: 1 kind failed"));
        });
    }

    /// The importer fails: its cause is shown and Brilliant Diamond's run goes on to its end.
    #[test]
    fn an_importer_that_fails_leaves_the_models_being_made() {
        let dir = crate::testdir::TestDir::new("beside-main-fails");
        let d = here(&dir);
        let main = format!("[Console]::Out.WriteLine('== import_letsgo_field.py'); {}; [Console]::Out.WriteLine('the field importer broke'); exit 3", awaits(&format!("{d}\\build-started")));
        let build = format!("Set-Content '{d}\\build-started' x; Start-Sleep -Seconds 2; Set-Content '{d}\\build-ended' x");
        let cancel = AtomicBool::new(false);
        with_cx(&cancel, |cx| {
            let mut beside = waiting(&dir, "exit 0", &build, 0);
            assert!(run_tool_beside(&mut ps(&main), cx, false, |_, _| {}, &mut beside).is_err());
            assert_eq!(cx.stop.as_ref().and_then(|s| s.cause.clone()).as_deref(), Some("the field importer broke"));
            assert_eq!(beside.finish(cx), Some((true, Ok(()))));
            assert!(dir.path().join("build-ended").exists());
        });
    }

    /// Stop (or Repair) while both run: both are ended at once and nothing is left running.
    #[test]
    fn a_stop_while_both_run_ends_both() {
        let dir = crate::testdir::TestDir::new("beside-cancel");
        let d = here(&dir);
        let main = format!("Set-Content '{d}\\main.pid' $PID; [Console]::Out.WriteLine('== import_letsgo_field.py'); Start-Sleep -Seconds 100");
        let build = format!("Set-Content '{d}\\side.pid' $PID; Start-Sleep -Seconds 100");
        let cancel = Arc::new(AtomicBool::new(false));
        let (flag, side_pid) = (cancel.clone(), dir.path().join("side.pid"));
        let stopper = std::thread::spawn(move || {
            wait_for(&side_pid);
            flag.store(true, Ordering::SeqCst);
        });
        with_cx(&cancel, |cx| {
            let mut beside = waiting(&dir, "exit 0", &build, 0);
            let out = run_tool_beside(&mut ps(&main), cx, false, |_, _| {}, &mut beside);
            assert_eq!(out, Err(CANCELLED.to_string()));
            assert!(!alive(&dir.path().join("main.pid")) && !alive(&dir.path().join("side.pid")), "a helper was left running");
            assert_eq!(beside.finish(cx), None);
        });
        stopper.join().unwrap();
    }

    /// Stop while the importer has ended and the part waits for the models: their run is ended and the part answers with the cancel.
    #[test]
    fn a_stop_while_the_part_waits_for_the_models_ends_them() {
        let dir = crate::testdir::TestDir::new("beside-cancel-late");
        let d = here(&dir);
        let main = format!("[Console]::Out.WriteLine('== import_letsgo_field.py'); {}", awaits(&format!("{d}\\side.pid")));
        let build = format!("Set-Content '{d}\\side.pid' $PID; Start-Sleep -Seconds 100");
        let cancel = Arc::new(AtomicBool::new(false));
        with_cx(&cancel, |cx| {
            let mut beside = waiting(&dir, "exit 0", &build, 0);
            assert!(run_tool_beside(&mut ps(&main), cx, false, |_, _| {}, &mut beside).is_ok());
            cancel.store(true, Ordering::SeqCst);
            assert_eq!(beside.finish(cx), Some((true, Err(CANCELLED.to_string()))));
            assert!(!alive(&dir.path().join("side.pid")), "the models' run was left running");
        });
    }

    /// No room for both: nothing starts beside, no refusal comes of it, and the part does it all itself.
    #[test]
    fn without_room_for_both_nothing_is_started_beside() {
        let dir = crate::testdir::TestDir::new("beside-room");
        let d = here(&dir);
        let main = "[Console]::Out.WriteLine('== import_letsgo_field.py'); Start-Sleep -Seconds 2";
        let read = format!("Set-Content '{d}\\read-started' x");
        let cancel = AtomicBool::new(false);
        with_cx(&cancel, |cx| {
            let mut beside = waiting(&dir, &read, "exit 0", u64::MAX);
            assert!(run_tool_beside(&mut ps(main), cx, false, |_, _| {}, &mut beside).is_ok());
            assert!(!dir.path().join("read-started").exists());
            assert_eq!(beside.finish(cx), None);
        });
    }

    /// The part after a run beside: models made = only taken into the game (also when a kind failed, and then the part says so); a reading that
    /// failed = the way back (the unpack).
    #[test]
    fn the_part_after_a_run_beside_takes_what_was_made_or_the_way_back() {
        for (name, built, failed) in [("made", true, false), ("a-kind-failed", true, true), ("read-failed", false, true)] {
            let dir = crate::testdir::TestDir::new(&format!("beside-part-{name}"));
            let keys = dir.path().join("prod.keys");
            std::fs::write(&keys, "header_key = 00\n").unwrap();
            let bd = bd_for_test(&keys);
            let stop = Stop { cause: Some("bdsp: no".into()), script: None, stages: String::new() };
            let work = dir.path().join("work");
            let end = if failed { Err(ToolFailed { message: "helper exit code 1".into(), stop }) } else { Ok(()) };
            // A run that failed only some kinds wrote its list: what it names is taken in (without a list the run died and nothing is).
            if built && failed {
                let list = bd_made_list(&dir.path().join("game"));
                std::fs::create_dir_all(list.parent().unwrap()).unwrap();
                std::fs::write(list, "{}").unwrap();
            }
            let mut beside = BdBeside::Done { built, end, work: work.clone() };
            let cancel = AtomicBool::new(false);
            let mut commands: Vec<String> = Vec::new();
            let mut run = |_: &mut Ctx, cmd: &mut std::process::Command| {
                commands.push(cmd.get_args().map(|a| a.to_string_lossy().into_owned()).collect::<Vec<_>>().join(" "));
                Ok(vec![])
            };
            let result = with_cx(&cancel, |cx| {
                let result = import_bdsp_with(&bd, &dir.path().join("game"), &work, cx, None, Some(40 << 30), &mut run, Some(&mut beside));
                if built && failed {
                    assert_eq!(cx.stop.as_ref().and_then(|s| s.cause.clone()).as_deref(), Some("bdsp: no"));
                }
                result
            });
            assert_eq!(commands.len(), 1, "{name}: {commands:?}");
            if built {
                assert!(commands[0].contains("--take-made") && commands[0].contains("bdsp-made"), "{name}: {commands:?}");
                assert_eq!(result.is_err(), failed, "{name}");
            } else {
                assert!(commands[0].contains("hactool"), "the way back unpacks: {commands:?}");
                assert_eq!(result, Ok(()));
            }
        }
    }

    /// The models' run beside writes into the work folder, never the game, and shares its memory claims.
    #[test]
    fn the_run_beside_writes_into_its_own_folder() {
        let dir = crate::testdir::TestDir::new("beside-own-folder");
        let keys = dir.path().join("prod.keys");
        std::fs::write(&keys, "header_key = 00\n").unwrap();
        let kinds = vec!["152".to_string()];
        let BdBeside::Waiting { build, .. } = bd_beside(&bd_for_test(&keys), dir.path(), dir.path(), Some(&kinds)) else { panic!("not waiting") };
        let args: Vec<_> = build.get_args().map(|a| a.to_string_lossy().into_owned()).collect();
        assert_eq!(args.last().map(String::as_str), Some(&*bd_made_dir(dir.path()).to_string_lossy()));
        assert!(args.iter().any(|a| a == "--kinds=152") && args.iter().any(|a| a == "--no-balls"), "{args:?}");
        let envs: Vec<_> = build.get_envs().map(|(k, _)| k.to_string_lossy().into_owned()).collect();
        assert!(envs.iter().any(|k| k == "FR3D_IMPORT_CLAIMS") && envs.iter().any(|k| k == "FR3D_IMPORT_BESIDE"), "{envs:?}");
    }

    #[test]
    fn the_work_folder_is_sized_for_both_at_once() {
        assert_eq!(work_need(Some(20 << 30), Some(14 << 30)), (20 << 30) + BDSP_READ_IN_PLACE);
        assert_eq!(work_need(Some(8 << 30), Some(14 << 30)), 14 << 30);
        assert_eq!(work_need(Some(8 << 30), None), 8 << 30);
        assert_eq!(work_need(None, None), 1 << 30);
    }

    /// A helper that ends and leaves a program behind that still holds its pipes (a stand-in: cmd starts a ping in the background and ends): the lines
    /// printed are kept, Setup goes on within seconds, and the program left behind is ended with the helper's tree. It used to wait for the ping.
    #[test]
    fn a_program_left_behind_on_the_pipe_does_not_hold_setup_for_ever() {
        let st: Shared = Default::default();
        let cancel = AtomicBool::new(false);
        let repaint = || {};
        let mut cx = Ctx { st: &st, cancel: &cancel, repaint: &repaint, log: None, began: std::time::Instant::now(), stop: None, stopped: Vec::new() };
        let mut cmd = system::hidden("cmd.exe");
        cmd.args(["/C", "start /B ping -n 40 127.0.0.1 > nul & echo the last line"]);
        let began = std::time::Instant::now();
        let out = run_tool_with(&mut cmd, &mut cx, false, |_, _| {});
        let took = began.elapsed();
        let lines = out.expect("the helper ended well");
        assert!(lines.iter().any(|l| l == "the last line"), "{lines:?}");
        assert!(took < Duration::from_secs(20), "Setup waited {took:?} for a program the helper left behind");
    }

    fn signs(pulse: u64, activity: &str) -> Status {
        Status { pulse, activity: activity.into(), ..Default::default() }
    }

    /// The window says it after five minutes with no sign of work, at once not before, and the line goes with the next sign of any kind.
    #[test]
    fn the_window_says_it_after_five_quiet_minutes_and_the_next_sign_takes_it_away() {
        let mut watch = QuietWatch::default();
        let min = |m: u64| Duration::from_secs(m * 60);
        assert_eq!(watch.look(&signs(7, "Building"), min(0)), None);
        assert_eq!(watch.look(&signs(7, "Building"), min(4) + Duration::from_secs(59)), None, "not yet five minutes");
        assert_eq!(watch.look(&signs(7, "Building"), min(5)), Some(5));
        assert_eq!(watch.look(&signs(7, "Building"), min(8)), Some(8));
        assert_eq!(watch.look(&signs(8, "Building"), min(9)), None, "a sign of work (processor time, bytes, a line)");
        assert_eq!(watch.look(&signs(8, "Building"), min(13)), None);
        assert_eq!(watch.look(&signs(8, "Building"), min(14)), Some(5));
        assert_eq!(watch.look(&signs(8, "Next step"), min(15)), None, "what the window shows moved");
        let mut done = signs(8, "Next step");
        done.finished = true;
        assert_eq!(watch.look(&done, min(40)), None, "nothing is said of a finished job");
    }

    #[test]
    fn the_quiet_line_names_what_stop_keeps() {
        let line = quiet_line(5);
        assert_eq!(line, "Nothing has happened for 5 minutes. You can stop and start again: the parts already finished are kept.");
    }

    fn helper_job(script: &str) -> (Shared, Arc<AtomicBool>, std::thread::JoinHandle<()>) {
        let st: Shared = Default::default();
        let cancel = Arc::new(AtomicBool::new(false));
        let (st2, cancel2, script) = (st.clone(), cancel.clone(), script.to_string());
        let handle = std::thread::spawn(move || {
            let repaint = || {};
            let mut cx = Ctx { st: &st2, cancel: &cancel2, repaint: &repaint, log: None, began: std::time::Instant::now(), stop: None, stopped: Vec::new() };
            let mut cmd = system::hidden("powershell.exe");
            cmd.args(["-NoProfile", "-NonInteractive", "-Command", &script]);
            let _ = run_tool_with(&mut cmd, &mut cx, false, |_, _| {});
            st2.lock().unwrap_or_else(std::sync::PoisonError::into_inner).finished = true;
        });
        (st, cancel, handle)
    }

    /// A clock for `watch_clocked` that runs on the job's own state: each look is one virtual second, and `each` moves the job
    /// (a line printed, a pulse) at that second. The job ends after `until` looks. Nothing here reads the wall clock.
    fn virtual_clock<'a>(st: &'a Shared, until: u64, mut each: impl FnMut(&mut Status, u64) + 'a) -> impl FnMut() -> Duration + 'a {
        let mut second = 0u64;
        move || {
            second += 1;
            let mut s = st.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
            if second > until {
                s.finished = true;
            } else {
                each(&mut s, second);
            }
            Duration::from_secs(second)
        }
    }

    /// The limit is 4 s here; the step prints a line every second for 12 s, three times past it.
    #[test]
    fn a_step_that_keeps_printing_past_the_limit_is_never_ended() {
        let st: Shared = Default::default();
        let clock = virtual_clock(&st, 12, |s, _| s.lines += 1);
        assert_eq!(watch_clocked(&st, Duration::from_secs(4), Duration::from_secs(12), clock), None, "a step that is still printing was ended");
    }

    /// A step that writes files and prints nothing is still working (the unpacking step does exactly this).
    #[test]
    fn a_silent_step_that_keeps_writing_files_is_never_ended() {
        let st: Shared = Default::default();
        let clock = virtual_clock(&st, 12, |s, _| s.pulse += 1);
        assert_eq!(watch_clocked(&st, Duration::from_secs(4), Duration::from_secs(600), clock), None, "a step that is still writing was ended");
    }

    #[test]
    fn a_truly_silent_step_is_still_ended() {
        let st: Shared = Default::default();
        st.lock().unwrap().activity = "Building Let's Go models: scenery (1 of 7)".into();
        let clock = virtual_clock(&st, 100, |_, _| {});
        let (doing, silent, printed_nothing) = watch_clocked(&st, Duration::from_secs(4), Duration::from_secs(600), clock).expect("a silent step was not ended");
        assert!(!printed_nothing, "the first limit is the no-progress one");
        assert_eq!(doing, "building let's go models: scenery (1 of 7)");
        assert_eq!(silent, Duration::from_secs(5), "ended on the first look past the limit");
    }

    /// A helper that spins the processor and prints nothing moves the pulse for ever: the second, longer limit ends it.
    #[test]
    fn a_helper_that_spins_and_says_nothing_is_ended_by_the_hard_limit() {
        let st: Shared = Default::default();
        let clock = virtual_clock(&st, 1000, |s, _| s.pulse += 1);
        let (_, silent, printed_nothing) = watch_clocked(&st, Duration::from_secs(600), Duration::from_secs(5), clock).expect("a spinning step was never ended");
        assert_eq!(silent, Duration::from_secs(6), "ended on the first look past the hard limit");
        assert!(printed_nothing, "the hard limit is the printed-nothing one");
    }

    /// The real path. A helper that prints three lines and ends at once: the job counts all three, however fast it ends (its pipes
    /// are read to the end, not only at the looks); the test reads the job's state once the job is done, never the clock.
    #[test]
    fn a_fast_helper_has_every_line_counted() {
        let (st, _cancel, handle) = helper_job("1..3 | ForEach-Object { [Console]::Out.WriteLine('line') }");
        handle.join().unwrap();
        let s = st.lock().unwrap();
        assert!(s.finished);
        assert_eq!(s.lines, 3, "a printed line was lost");
    }

    /// A helper that prints a line and keeps running: the job counts the line (the state is the signal, never the clock), and
    /// cancelling it, as Setup does on a stall, ends the helper's tree and the job.
    #[test]
    fn a_cancel_ends_a_helper_that_is_still_running() {
        let (st, cancel, handle) = helper_job("[Console]::Out.WriteLine('up'); while ($true) { Start-Sleep -Milliseconds 50 }");
        while st.lock().unwrap_or_else(std::sync::PoisonError::into_inner).lines == 0 {
            std::thread::yield_now();
        }
        cancel.store(true, Ordering::SeqCst);
        handle.join().unwrap();
        assert!(st.lock().unwrap().finished, "the cancelled job never finished");
    }

    #[test]
    fn the_work_folder_is_removed_when_a_run_stops() {
        let dir = crate::testdir::TestDir::new("work-guard");
        let work = dir.path().join("work");
        std::fs::create_dir_all(work.join("letsgo")).unwrap();
        std::fs::write(work.join("letsgo/file.bin"), b"x").unwrap();
        // A note of the test's own: the real one in %TEMP% belongs to a Setup that may be running on this PC.
        let note = dir.path().join("note.txt");
        std::fs::write(&note, b"x").unwrap();
        let unwound = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let _guard = WorkGuard(work.clone(), note.clone());
            panic!("a run stops");
        }));
        assert!(unwound.is_err());
        assert!(!work.exists(), "the work folder was left behind");
        assert!(!note.exists(), "its note was left behind");
    }

    #[test]
    fn every_arena_counts_on_the_drive() {
        // 35 arenas more than the four the 3,247 + 1,478 MB were measured with, about 5 MB each (measured on those four)
        assert_eq!(LETSGO_MADE, (3_247 + 1_478 + 180) << 20);
    }

    /// The moves made as their games made them are files too (their sounds, pictures and parts: about 100 MiB of Let's Go's).
    #[test]
    fn the_made_moves_count_on_the_drive() {
        let without = ["import_letsgo_field.py"];
        let with = ["import_letsgo_field.py", "import_letsgo_effects.py"];
        assert_eq!(super::letsgo_made(&with), super::letsgo_made(&without) + (100 << 20));
    }

    #[test]
    fn the_worlds_stage_counts_on_the_drive_with_what_the_rest_makes() {
        let without = ["import_letsgo_field.py"];
        let with = ["import_letsgo_field.py", "import_letsgo_world.py"];
        assert_eq!(super::letsgo_made(&with), super::letsgo_made(&without) + (2_060 << 20));
    }

    #[test]
    fn the_made_world_stays_when_scenery_and_rooms_are_made_again() {
        let dir = crate::testdir::TestDir::new("world-setup");
        let (from, to) = (dir.path().join("from"), dir.path().join("to"));
        for file in ["world/whole", "scenery.json", "rooms/rooms.json"] {
            std::fs::create_dir_all(from.join(file).parent().unwrap()).unwrap();
            std::fs::write(from.join(file), "x").unwrap();
        }
        super::copy_what_stays(&from, &to, true, true).unwrap();
        assert!(to.join("world/whole").is_file() && !to.join("scenery.json").exists() && !to.join("rooms").exists());
        super::clear_made(&from, true, true).unwrap();
        assert!(from.join("world/whole").is_file() && !from.join("scenery.json").exists() && !from.join("rooms").exists());
    }

    #[test]
    fn the_world_stage_alone_is_handed_the_brilliant_diamond_files() {
        let bd = (std::path::Path::new("bd.nsp"), None, std::path::Path::new("prod.keys"));
        let handed = |bd: Option<BdFiles>, scripts: &[&str]| {
            let mut cmd = std::process::Command::new("x");
            super::bd_for_world(&mut cmd, bd, scripts);
            cmd.get_envs().filter_map(|(k, v)| v.map(|v| format!("{}={}", k.to_string_lossy(), v.to_string_lossy()))).collect::<Vec<_>>()
        };
        let world = ["import_letsgo_world.py"];
        assert_eq!(handed(Some(bd), &world), ["FR3D_BD_GAME=bd.nsp", "FR3D_BD_KEYS=prod.keys"]);
        assert!(handed(Some(bd), &["import_letsgo_field.py"]).is_empty());
        assert!(handed(None, &world).is_empty());
    }

    #[test]
    fn an_updates_world_row_hands_the_stage_its_places_alone() {
        let row = |group: &str, areas: Option<Vec<&str>>| {
            let mut r = crate::notes::recipes().remove(0);
            r.group = group.into();
            r.areas = areas.map(|a| a.into_iter().map(String::from).collect());
            r
        };
        let handed = |groups: &[crate::notes::Recipe]| {
            let mut cmd = std::process::Command::new("x");
            super::world_areas(&mut cmd, groups);
            cmd.get_envs().filter_map(|(_, v)| v.map(|v| v.to_string_lossy().into_owned())).collect::<Vec<_>>()
        };
        assert_eq!(handed(&[row("letsgo_world", Some(vec!["road001", "town001"]))]), ["road001,town001"]);
        assert!(handed(&[row("letsgo_world", None)])[0].starts_with("all:"), "the whole world: every place made again");
        assert!(handed(&[row("letsgo_world", Some(vec![]))]).is_empty(), "no place named: the records stand");
        assert!(handed(&[row("letsgo_rooms", Some(vec!["road001"]))]).is_empty());
    }

    /// An update's new rows, one of them saying "all", hand the stage the whole world by name; rows that name places hand it those alone.
    #[test]
    fn an_update_whose_row_names_the_whole_world_hands_it_to_the_stage() {
        let table = crate::notes::recipes();
        let world = table.iter().find(|r| r.group == "letsgo_world").unwrap();
        assert!(world.rows.iter().any(|row| row.areas.iter().any(|a| a == "all")), "the table holds rows that say all");
        let root = std::env::temp_dir().join(format!("fr3d-world-all-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("assets/letsgo/world")).unwrap();
        std::fs::write(root.join("assets/letsgo/world/index.json"), "{}").unwrap();
        std::fs::write(root.join("assets/letsgo/world/whole"), "").unwrap();
        let files = vec![crate::notes::Source { name: "game.nsp".into(), size: 7, fingerprint: "abc".into() }];
        let mut note = crate::notes::note("letsgo_world", files.clone(), "");
        note.rows.retain(|id| id == "w1-whole-world");
        crate::notes::write(&root, &[note]).unwrap();
        let groups: Vec<_> = crate::notes::to_make(&root, "Let's Go", &files, false).into_iter().filter(|g| g.group == "letsgo_world").collect();
        assert_eq!(groups.len(), 1);
        let mut cmd = std::process::Command::new("x");
        super::world_areas(&mut cmd, &groups);
        let handed: Vec<String> = cmd.get_envs().filter_map(|(_, v)| v.map(|v| v.to_string_lossy().into_owned())).collect();
        assert!(handed.len() == 1 && handed[0].starts_with("all:"), "{handed:?}");
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn a_refused_place_of_the_world_is_noted_for_the_world_and_not_for_the_scenery() {
        let stopped: Vec<(String, String)> = vec![("town001".into(), "world".into()), ("villa".into(), "world dress".into()), ("pewter".into(), "borders".into())];
        assert_eq!(super::stopped_of("letsgo_world", &stopped), ["town001", "villa"]);
        assert_eq!(super::stopped_of("letsgo_scenery", &stopped), ["pewter"]);
        assert!(super::stopped_of("letsgo_rooms", &stopped).is_empty());
    }

    #[test]
    fn a_missing_game_file_stops_the_world_in_the_players_words() {
        let stop = Stop { script: Some("import_letsgo_world.py".into()), cause: Some("FileNotFoundError: [Errno 2] No such file".into()), ..Default::default() };
        let said = letsgo_stop_message(Some(&stop), &["import_letsgo_world.py"]);
        assert_eq!(said, "A file the world is made from is missing from your Let's Go game. Check that the game and its update are complete, then run Setup again.");
    }

    #[test]
    fn a_world_made_without_brilliant_diamond_is_made_again_once_it_is_added() {
        let dir = crate::testdir::TestDir::new("world-undressed");
        let world = dir.path().join("assets/letsgo/world");
        std::fs::create_dir_all(&world).unwrap();
        let mut row = crate::notes::recipes().remove(0);
        row.group = "letsgo_world".into();
        let names = |has_bd: bool, groups: &[crate::notes::Recipe]| {
            super::with_undressed_world_of(std::slice::from_ref(&row), dir.path(), groups.to_vec(), has_bd).into_iter().map(|g| g.group).collect::<Vec<_>>()
        };
        assert!(names(true, &[]).is_empty(), "no whole world: nothing to dress");
        std::fs::write(world.join("whole"), "").unwrap();
        assert_eq!(names(true, &[]), ["letsgo_world"]);
        // Dressed, not made again: the places that did not change keep their records.
        let added = super::with_undressed_world_of(std::slice::from_ref(&row), dir.path(), Vec::new(), true);
        assert_eq!(added[0].areas.as_deref(), Some(&[][..]));
        assert!(names(false, &[]).is_empty());
        assert_eq!(names(true, std::slice::from_ref(&row)), ["letsgo_world"]);
        std::fs::write(world.join("dressed"), "").unwrap();
        assert!(names(true, &[]).is_empty());
    }

    #[test]
    fn the_world_stage_says_its_step_and_its_places_and_neither_is_taken_for_a_stop() {
        let mut out = ToolOutput::default();
        out.push("== import_letsgo_world.py".to_string());
        assert_eq!(world_progress(&out.progress_text()), None);
        out.push("world: step 1 of 5: Reading the world from your Let's Go".to_string());
        assert_eq!(world_progress(&out.progress_text()), Some((0.0, "Reading the world from your Let's Go".to_string())));
        out.push("world: step 4 of 5: Making the models and pictures of every place".to_string());
        out.push("world: place 83 of 415".to_string());
        out.push("world: town001 made (3 files, 2 objects placed)".to_string());
        let (fraction, words) = world_progress(&out.progress_text()).unwrap();
        assert_eq!(words, "place 83 of 415");
        assert!((fraction - 0.95 * 83.0 / 415.0).abs() < 1e-6, "{fraction}");
        out.push("world: step 5 of 5: Dressing the added places from your Brilliant Diamond".to_string());
        assert_eq!(world_progress(&out.progress_text()), Some((0.95, "Dressing the added places from your Brilliant Diamond".to_string())));
        let lines: Vec<String> = ["== import_letsgo_world.py", "world: the PC ran out of memory to go on (about 1.0 GB can still be given, 3 GB is needed)", "world: place 2 of 415", "world: step 4 of 5: x"]
            .iter().map(|l| l.to_string()).collect();
        let cause = stop_cause(&lines).unwrap();
        assert!(cause.contains("ran out of memory"), "{cause}");
        let stop = Stop { cause: Some("world: no".into()), script: Some("import_letsgo_world.py".into()), stages: "== import_letsgo_world.py".into() };
        assert!(!letsgo_stop_message(Some(&stop), &LETSGO_SCRIPTS).contains("the the"));
    }

    #[test]
    fn the_pokemon_line_is_kept_for_the_part_text() {
        let mut out = ToolOutput::default();
        for l in ["== import_letsgo_pokemon.py", "pokemon 3/151 bulbasaur: imported (ok, 0.70 m)", "pokemon: fine-tune rows {}", "pokemon 4/151 ivysaur: failed (x)"] {
            out.push(l.to_string());
        }
        assert_eq!(pokemon_progress(&out.progress_text()), Some((4, 151)));
    }

    #[test]
    fn the_brilliant_diamond_bar_moves_with_the_importers_lines() {
        let mut out = ToolOutput::default();
        assert_eq!(bdsp_bar(&out.progress_text()), None);
        for l in ["bdsp: 268 kinds asked, 268 in the game table", "bdsp: 268 variants to make"] {
            out.push(l.to_string());
        }
        assert_eq!(bdsp_bar(&out.progress_text()), None, "only the lines that say where it is count");
        out.push("bdsp: variant 67/268 shiny-025: made (3 s)".to_string());
        let (text, fraction) = bdsp_bar(&out.progress_text()).unwrap();
        assert_eq!(text, "Building Brilliant Diamond's Pokémon: 67 of 268");
        assert!((fraction - (0.25 + 0.7 * 67.0 / 268.0)).abs() < 1e-6, "{fraction}");
        out.push("bdsp: variant 268/268 x: failed: boom (1 s)".to_string());
        assert!((bdsp_bar(&out.progress_text()).unwrap().1 - 0.95).abs() < 1e-6, "the last variant fills to 95%");
        out.push("bdsp: balls (4 s)".to_string());
        assert_eq!(bdsp_bar(&out.progress_text()), Some(("Building Brilliant Diamond's Pokémon: the balls".to_string(), 0.95)));
    }

    #[test]
    fn the_brilliant_diamond_bar_starts_at_a_quarter_when_the_game_files_are_open_and_never_divides_by_nothing() {
        for line in ["bdsp: game files unpacked (586 s)", "bdsp: game files read in place (127 files, 20 MB written)"] {
            let mut out = ToolOutput::default();
            out.push(line.to_string());
            assert_eq!(bdsp_bar(&out.progress_text()), Some(("Building Brilliant Diamond's Pokémon".to_string(), 0.25)), "{line}");
        }
        assert_eq!(bdsp_bar("bdsp: variant 3/0 x: made (1 s)"), None);
        assert_eq!(bdsp_bar("bdsp: variant x/9 y: made (1 s)"), None);
    }

    #[test]
    fn the_brilliant_diamond_lines_reach_the_setup_log_and_no_other_bdsp_line_does() {
        let mut out = ToolOutput::default();
        for l in ["bdsp: PokemonInfo row fields: A, B", "bdsp: variant 1/9 a: made (2 s)", "bdsp: balls (4 s)", "bdsp: 9 of 9 models written (3 balls), 0 failed, 12 s"] {
            out.push(l.to_string());
        }
        assert_eq!(out.fresh, ["bdsp: variant 1/9 a: made (2 s)", "bdsp: balls (4 s)"]);
    }

    /// D-1466: what a run's importers print, one step after another: each step's line reaches the log as it comes, an end with its minutes.
    #[test]
    fn a_made_up_runs_log_holds_a_line_for_every_step_with_its_minutes() {
        let mut out = ToolOutput::default();
        let mut printed = vec!["== import_letsgo_field.py r o".to_string()];
        for step in ["the parts", "water: borders", "water: wet rules", "water: late bare", "water: far reach", "walls"] {
            printed.push(format!("field clock: {step} began 11:00:00.0"));
            printed.push(format!("field clock: {step} ended 11:02:00.0, 120.0 s"));
        }
        for script in ["rooms", "kit", "trainers", "pokemon", "effects", "items"] {
            printed.push(format!("== import_letsgo_{script}.py r o"));
            printed.push(format!("== import_letsgo_{script}.py took 90 s"));
        }
        printed.push("rooms slowest: step CeladonCity_Gym: find plant: 150.0 s".to_string());
        printed.push("rooms slowest:  1. CeladonCity_Gym 842.9 s, peak 1.38 GB, 4 piece(s)".to_string());
        printed.push("rooms timing: 252 units, 3.1 at once on average, held 2 s for a free worker, 0 s by the memory gate".to_string());
        printed.push("field timing: parts 90 s".to_string());
        printed.push("memory share: free 20.1 GB, field 13.0 GB, rooms 4.0 GB".to_string());
        printed.push("models clock: Brilliant Diamond began".to_string());
        printed.push("wet:route23 ran out of memory: made again alone".to_string());
        printed.push("field key: 158 maps kept by their keys".to_string());
        printed.push("rooms: 40 rooms were finished by the run that stopped: kept".to_string());
        printed.push("bdsp: 12 of them made whole by the run that stopped".to_string());
        for l in &printed {
            out.push(l.clone());
            out.push("rooms: a line of no step".to_string());
        }
        let logged: Vec<String> = out.fresh.iter().map(|l| super::with_minutes(l)).collect();
        assert_eq!(logged.len(), printed.len());
        for (line, was) in logged.iter().zip(&printed) {
            assert!(line.starts_with(was.as_str()), "{line}");
        }
        assert!(logged.contains(&"field clock: the parts ended 11:02:00.0, 120.0 s (2.0 min)".to_string()));
        assert!(logged.contains(&"== import_letsgo_pokemon.py took 90 s (1.5 min)".to_string()));
        assert!(logged.contains(&"rooms slowest: step CeladonCity_Gym: find plant: 150.0 s (2.5 min)".to_string()));
        assert!(logged.contains(&"field clock: walls began 11:00:00.0".to_string()), "a start says no minutes");
    }

    #[test]
    fn the_people_alone_get_the_kit_and_nothing_else_of_the_scenery() {
        let root = std::env::temp_dir().join(format!("fr3d-copy-kit-alone-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let from = root.join("from");
        std::fs::create_dir_all(from.join("rooms")).unwrap();
        std::fs::create_dir_all(from.join("kit")).unwrap();
        for f in ["rooms/a.glb", "kit/b.glb", "pallet_ground.glb"] {
            std::fs::write(from.join(f), b"x").unwrap();
        }
        let to = root.join("to");
        super::copy_kit_alone(&from, &to).unwrap();
        assert_eq!(["rooms/a.glb", "kit/b.glb", "pallet_ground.glb"].map(|f| to.join(f).is_file()), [false, true, false]);
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn what_a_remake_empties_is_not_copied_first() {
        let root = std::env::temp_dir().join(format!("fr3d-copy-what-stays-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let from = root.join("from");
        std::fs::create_dir_all(from.join("rooms")).unwrap();
        std::fs::create_dir_all(from.join("parts")).unwrap();
        for f in ["rooms/a.glb", "parts/b.glb", "pallet_ground.glb"] {
            std::fs::write(from.join(f), b"x").unwrap();
        }
        let have = |to: &std::path::Path| ["rooms/a.glb", "parts/b.glb", "pallet_ground.glb"].map(|f| to.join(f).is_file());
        for (n, (scenery, rooms, left)) in [(true, false, [true, false, false]), (false, true, [false, true, true]), (true, true, [false; 3])].into_iter().enumerate() {
            let to = root.join(format!("to{n}"));
            super::copy_what_stays(&from, &to, scenery, rooms).unwrap();
            assert_eq!(have(&to), left, "scenery {scenery}, rooms {rooms}");
        }
        std::fs::remove_dir_all(&root).unwrap();
    }

    /// D-1426: a part that ends with an error, or a cancel, goes on to the run's own cleanup: what was made whole must outlive it.
    #[test]
    fn a_part_that_fails_or_a_cancel_keeps_what_was_made_and_the_next_run_takes_it() {
        let t = crate::testdir::TestDir::new("fail-keeps");
        let (install, work) = (t.path().join("install"), t.path().join("work"));
        std::fs::create_dir_all(install.join(crate::romfs_cache::FOLDER)).unwrap();
        let scenery = ["importer", "repo", "rust-prototype", "assets", "letsgo"].iter().fold(work.clone(), |p, s| p.join(s));
        let stamp = crate::goes_on::stamp("game", &["a.py"], None, None);
        let made = || {
            std::fs::create_dir_all(scenery.join("rooms/.made")).unwrap();
            std::fs::write(scenery.join("pallet_0.glb"), b"whole map").unwrap();
            std::fs::write(scenery.join("rooms/.made/bedroom.json"), b"{}").unwrap();
            crate::goes_on::begin(&work, &install, &stamp);
        };
        made();
        super::clear_work(&work);
        assert!(!work.exists());
        let next = t.path().join("next");
        assert!(crate::goes_on::take(&install, &stamp, &next), "the work of a run that failed is gone");
        assert_eq!(std::fs::read(next.join("letsgo/pallet_0.glb")).unwrap(), b"whole map");
        // A run that ended well: nothing is kept.
        made();
        crate::goes_on::end(&work, &install);
        super::clear_work(&work);
        assert!(!work.exists() && !crate::goes_on::take(&install, &stamp, &t.path().join("after")));
    }

    /// The installed scenery was not copied because the stopped run's was to take its place: when that could not be moved, the copy is made after all,
    /// else the game would be left with only the maps this run makes.
    #[test]
    fn a_kept_scenery_that_does_not_arrive_has_the_installed_one_copied_after_all() {
        let t = crate::testdir::TestDir::new("take-up");
        let (install, assets) = (t.path().join("install"), t.path().join("assets"));
        std::fs::create_dir_all(install.join(crate::romfs_cache::FOLDER)).unwrap();
        let mut copies = 0;
        for (went_on, want) in [(true, 1), (false, 1)] {
            let took = super::take_up(&install, "no stamp", &assets, went_on, &mut || {
                copies += 1;
                Ok(())
            });
            assert_eq!(took, Ok(false));
            assert_eq!(copies, want, "went on {went_on}");
        }
        std::fs::create_dir_all(assets.join("letsgo")).unwrap();
        assert_eq!(super::take_up(&install, "no stamp", &assets, true, &mut || Err("copied".into())), Ok(false), "it arrived: nothing to copy");
    }

    /// D-1454: a run that ends well and does not make Brilliant Diamond's models leaves no records of a stopped one in the game.
    #[test]
    fn a_good_run_that_never_makes_brilliant_diamond_leaves_no_records_of_it() {
        let t = crate::testdir::TestDir::new("bd-leftovers");
        let made = t.path().join("assets").join("models").join(".made");
        for (bd_made, ended_well, stays) in [(false, false, true), (true, true, true), (false, true, false)] {
            std::fs::create_dir_all(&made).unwrap();
            std::fs::write(made.join("bd-bd0152.json"), b"{}").unwrap();
            std::fs::write(made.join("bd.stamp"), b"files=x").unwrap();
            super::drop_bd_leftovers(t.path(), bd_made, ended_well);
            assert_eq!(made.exists(), stays, "made {bd_made}, ended well {ended_well}");
        }
    }

    /// A run that makes only the made world copies and replaces that folder alone: the old scenery's files are not rewritten.
    #[test]
    fn a_run_that_writes_one_folder_of_the_scenery_replaces_that_folder_alone() {
        assert_eq!(super::letsgo_parts(&["import_letsgo_world.py"]), Some(vec!["world"]));
        assert_eq!(super::letsgo_parts(&["import_letsgo_rooms.py", "import_letsgo_pokemon.py", "import_letsgo_world.py"]), Some(vec!["rooms", "world"]));
        assert_eq!(super::letsgo_parts(&["import_letsgo_field.py", "import_letsgo_world.py"]), None, "the field script writes at the top");
        assert_eq!(super::letsgo_parts(&["import_letsgo_spawns.py"]), None);
        let root = std::env::temp_dir().join(format!("fr3d-parts-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let (made, game) = (root.join("made"), root.join("game"));
        std::fs::create_dir_all(made.join("world")).unwrap();
        std::fs::create_dir_all(game.join("world")).unwrap();
        std::fs::write(made.join("world/index.json"), "new").unwrap();
        std::fs::write(game.join("world/index.json"), "old").unwrap();
        std::fs::write(game.join("a_0.glb"), "an old map").unwrap();
        super::put_letsgo(&made, &game, super::letsgo_parts(&["import_letsgo_world.py"]).as_deref()).unwrap();
        assert_eq!(std::fs::read_to_string(game.join("world/index.json")).unwrap(), "new");
        assert_eq!(std::fs::read_to_string(game.join("a_0.glb")).unwrap(), "an old map", "what no script wrote stays where it is");
        std::fs::remove_dir_all(&root).unwrap();
    }

    /// Setup's plan to its end with a world: the field script is in neither a first install's run nor an update's, and the importer is told the rest.
    #[test]
    fn a_setup_that_has_a_made_world_runs_no_field_script() {
        let all = crate::notes::recipes();
        let group = |name: &str| all.iter().find(|r| r.group == name).unwrap().clone();
        let root = std::env::temp_dir().join(format!("fr3d-skip-field-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        // A first install: every group of Let's Go's.
        let first: Vec<_> = all.iter().filter(|r| r.group.starts_with("letsgo_")).cloned().collect();
        let mut plan = super::letsgo_plan(&first);
        assert_eq!(plan.scripts.len(), super::LETSGO_SCRIPTS.len());
        assert!(super::without_replaced_field(&mut plan, &root));
        assert_eq!(plan.scripts, super::LETSGO_SCRIPTS[1..], "every other script, the kit among them");
        let cmd = super::letsgo_import_cmd(Path::new("work"), Path::new("romfs"), &plan.scripts, false, &plan);
        let args: Vec<String> = cmd.get_args().map(|a| a.to_string_lossy().into_owned()).collect();
        let only = &args[args.iter().position(|a| a == "--only").expect("--only") + 1];
        assert!(!only.contains("field") && only.contains("import_letsgo_kit.py") && only.contains("import_letsgo_world.py"), "{only}");
        // With the world made the game builds old rooms for the Pokemon Centers' upper floors alone: the rooms importer is told so.
        let told = |world: bool| {
            let mut cmd = super::letsgo_import_cmd(Path::new("work"), Path::new("romfs"), &plan.scripts, false, &plan);
            super::upper_rooms_only(&mut cmd, world);
            cmd.get_envs().find(|(k, _)| *k == std::ffi::OsStr::new("FR3D_LETSGO_UPPER_ROOMS")).map(|(_, v)| v.map(|v| v.to_string_lossy().into_owned()))
        };
        assert!(super::world_made(&plan.scripts, &root), "this run makes it");
        assert_eq!(told(true), Some(Some("1".to_owned())));
        assert_eq!(told(false), Some(None), "a variable the player's own environment holds must not narrow the rooms");
        // An update that names maps, in a game whose world stands whole: nothing of the field is left to run.
        let mut scenery = group("letsgo_scenery");
        scenery.areas = Some(vec!["route24".into()]);
        let mut plan = super::letsgo_plan(std::slice::from_ref(&scenery));
        assert!(!super::without_replaced_field(&mut plan, &root), "no world: the old maps are what the game draws");
        assert_eq!(plan.scripts, [super::LETSGO_SCRIPTS[0]]);
        std::fs::create_dir_all(root.join("assets/letsgo/world")).unwrap();
        std::fs::write(root.join("assets/letsgo/world/whole"), "").unwrap();
        assert!(super::without_replaced_field(&mut plan, &root));
        assert!(plan.scripts.is_empty() && plan.field_maps.is_none() && plan.keyed_maps.is_none());
        std::fs::remove_dir_all(&root).unwrap();
    }

    /// An update from 2.0.0, whose world stands whole: what the rows it lacks ask for runs, and no old field map is made.
    #[test]
    fn an_update_of_a_2_0_0_game_makes_no_old_field_map() {
        let root = std::env::temp_dir().join(format!("fr3d-from-2-0-0-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("assets/letsgo/world")).unwrap();
        std::fs::write(root.join("assets/letsgo/world/whole"), "").unwrap();
        let files = vec![crate::notes::Source { name: "game.nsp".into(), size: 7, fingerprint: "abc".into() }];
        let groups = ["letsgo_scenery", "letsgo_people", "letsgo_rooms", "letsgo_pokemon", "letsgo_effects", "letsgo_items", "letsgo_world"];
        // What the game reads under assets/letsgo, as 2.0.0 left it.
        let read = ["scenery.json", "route1_0.glb", "spawns.json", "kit/kit.json", "rooms/rooms.json", "rooms/lab_table.glb", "battle/grass.glb", "world/index.json"];
        for lacking in ["letsgo_world", "letsgo_rooms", "letsgo_scenery"] {
            let mut notes: Vec<_> = groups.iter().map(|g| crate::notes::note(g, files.clone(), "")).collect();
            notes.iter_mut().filter(|n| n.group == lacking).for_each(|n| {
                n.rows.pop();
            });
            crate::notes::write(&root, &notes).unwrap();
            let made = crate::notes::to_make(&root, "Let's Go", &files, false);
            assert!(made.iter().any(|g| g.group == lacking), "{lacking}");
            let mut plan = super::letsgo_plan(&made);
            super::without_replaced_field(&mut plan, &root);
            assert!(!plan.scripts.contains(&super::LETSGO_SCRIPTS[0]) && plan.field_maps.is_none(), "{lacking}: {:?}", plan.scripts);
            assert_eq!(plan.scripts.contains(&super::WORLD_SCRIPT), made.iter().any(|g| g.group == "letsgo_world"), "{lacking}");
            // Setup's copy there and back, the scripts changing nothing: every file the game reads is still there.
            let Some(parts) = super::letsgo_parts(&plan.scripts) else { continue };
            let (game, work) = (root.join("assets/letsgo"), root.join("work"));
            for file in read {
                std::fs::create_dir_all(game.join(file).parent().unwrap()).unwrap();
                std::fs::write(game.join(file), file).unwrap();
            }
            for part in super::parts_to_read(&parts, false, false).into_iter().filter(|p| game.join(p).is_dir()) {
                crate::system::copy_dir(&game.join(part), &work.join(part)).unwrap();
            }
            super::put_letsgo(&work, &game, Some(&parts)).unwrap();
            for file in read {
                assert!(game.join(file).is_file(), "{lacking}: {file}");
            }
            let _ = std::fs::remove_dir_all(&work);
        }
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn key_material_never_reaches_the_log() {
        assert_eq!(scrub("Failed to match key \"titlekek_00\", (value \"00112233445566778899aabbccddeeff\")"), "[line hidden]");
        assert_eq!(scrub("key = 00112233445566778899aabbccddeeff ok"), "key = [hidden] ok");
        assert_eq!(scrub("Saving romfs/bin/archive/field/x.gfpak"), "Saving romfs/bin/archive/field/x.gfpak");
        assert_eq!(scrub("Rights ID: 0100187003a36000000000000000000a"), "Rights ID: [hidden]");
        assert_eq!(scrub("size 1234 cafe"), "size 1234 cafe");
    }
}

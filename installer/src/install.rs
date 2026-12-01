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
/// Room the unpacked Let's Go game needs besides the two program files copied out of the NSPs.
const LETSGO_UNPACKED: u64 = 6 << 30;

#[derive(Clone, Debug)]
pub struct LetsGo {
    pub game: Nsp,
    pub update: Option<Nsp>,
    pub keys: Keys,
}

#[derive(Clone, Debug)]
pub struct Plan {
    pub dir: PathBuf,
    pub start_menu: bool,
    pub desktop: bool,
    pub rom: Option<Rom>,
    pub letsgo: Option<LetsGo>,
    pub fullscreen: Option<bool>,
    pub source: Source,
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
}

pub type Shared = Arc<Mutex<Status>>;

pub struct Job {
    pub status: Shared,
    pub cancel: Arc<AtomicBool>,
}

impl Plan {
    pub fn part_titles(&self) -> Vec<String> {
        let mut parts = vec!["Install the game".to_string()];
        if self.rom.is_some() {
            parts.push("Battle sprites and music from Pokémon FireRed".into());
        }
        if let Some(lg) = &self.letsgo {
            parts.push(format!("Models and scenery from {}", lg.game.game.name()));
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
    let status = Arc::new(Mutex::new(Status {
        parts: plan
            .part_titles()
            .into_iter()
            .map(|title| Part { title, state: State::Waiting, message: String::new() })
            .collect(),
        ..Default::default()
    }));
    let cancel = Arc::new(AtomicBool::new(false));
    let (st, stop) = (status.clone(), cancel.clone());
    std::thread::spawn(move || {
        // A panic here used to leave the job unfinished for ever: the window stuck on its step, and a
        // window-less run waiting at no CPU with nothing in any log (BL-2936). Now the running part
        // fails with a plain message, the rest are skipped, and the job finishes.
        let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| run(&plan, &st, &stop, &repaint)));
        let mut s = st.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        if let Err(panic) = outcome {
            let detail = panic_text(&*panic);
            let message = format!("Setup stopped unexpectedly. Run it again; what happened is in {}.", trail_path().display());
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
}

impl Ctx<'_> {
    fn activity(&self, text: &str, fraction: Option<f32>) {
        let mut s = self.st.lock().unwrap();
        s.activity = text.into();
        s.fraction = fraction;
        drop(s);
        (self.repaint)();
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

impl Drop for Updating {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

fn run(plan: &Plan, st: &Shared, cancel: &AtomicBool, repaint: &(dyn Fn() + Send)) {
    let mut cx = Ctx { st, cancel, repaint, log: None };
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
    let needs_tools = plan.rom.is_some() || plan.letsgo.is_some();
    let tools = if needs_tools { prepare_tools(plan, &work, &mut cx) } else { Ok(()) };

    if let Some(rom) = &plan.rom {
        cx.part(index, State::Running, "");
        let result = tools.clone().and_then(|_| import_firered(rom, &plan.dir, &work, &mut cx));
        if result.is_ok() {
            // BL-2928: what this import made, from which file (name, size, fingerprint; never the file).
            let sources: Vec<_> = crate::notes::fingerprint(&rom.path).into_iter().collect();
            let written = crate::notes::write(&plan.dir, &[
                crate::notes::note("firered_battle", sources.clone(), ""),
                crate::notes::note("firered_music", sources, ""),
            ]);
            if let Err(e) = written {
                cx.log(&format!("import note not written: {e}"));
            }
            // D-58: where the file was, so an update can add from it again by itself.
            if let Err(e) = crate::choices::remember_firered(&plan.dir, &rom.path) {
                cx.log(&format!("file location not remembered: {e}"));
            }
        }
        finish_part(&mut cx, index, result, "Battle sprites and music are ready.");
        index += 1;
    }
    if let Some(lg) = &plan.letsgo {
        cx.part(index, State::Running, "");
        let result = tools.clone().and_then(|_| import_letsgo(lg, &plan.dir, &work, &mut cx));
        if let Ok(added) = &result {
            // The game file and its update; the keys file is never fingerprinted or named.
            let sources: Vec<_> = std::iter::once(&lg.game.path)
                .chain(lg.update.as_ref().map(|u| &u.path))
                .filter_map(|p| crate::notes::fingerprint(p).ok())
                .collect();
            let written = crate::notes::write(&plan.dir, &[
                crate::notes::note("letsgo_scenery", sources.clone(), ""),
                crate::notes::note("letsgo_people", sources.clone(), ""),
                crate::notes::note("letsgo_rooms", sources.clone(), ""),
                crate::notes::note("letsgo_pokemon", sources, added.trim_end_matches('.')),
            ]);
            if let Err(e) = written {
                cx.log(&format!("import note not written: {e}"));
            }
            if let Err(e) = crate::choices::remember_letsgo(&plan.dir, lg) {
                cx.log(&format!("file locations not remembered: {e}"));
            }
        }
        let ok = match &result {
            Ok(added) if !added.is_empty() => format!("Let's Go models, scenery and battle arenas are ready. {added}"),
            _ => "Let's Go models, scenery and battle arenas are ready.".to_string(),
        };
        finish_part(&mut cx, index, result.map(|_| ()), &ok);
        index += 1;
    }
    if needs_tools {
        cx.activity("Cleaning up", None);
        let _ = std::fs::remove_dir_all(&work);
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
            cx.part(index, State::Failed, &e);
            false
        }
    }
}

/// Large temporary files go where there is room: the temp folder, else next to the install.
fn work_dir(plan: &Plan) -> PathBuf {
    let temp = std::env::temp_dir().join(format!("{APP_NAME} setup"));
    let need = plan.letsgo.as_ref().map_or(1 << 30, letsgo_space);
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

/// Where a work folder placed next to the install is noted while it exists.
fn work_note() -> PathBuf {
    std::env::temp_dir().join("fr3d-setup-work.txt")
}

pub fn letsgo_space(lg: &LetsGo) -> u64 {
    lg.game.program.size + lg.update.as_ref().map_or(0, |u| u.program.size) + LETSGO_UNPACKED
}

/// `existing`: the folder already held files (an update, a repair, or a kept save). Its copy step
/// can't be cancelled: stopping halfway would leave new and old game files mixed.
fn install_game(plan: &Plan, cx: &mut Ctx, existing: bool) -> Result<(), String> {
    let dir = &plan.dir;
    trail("checking the install folder");
    if system::in_use(&dir.join(GAME_EXE)) {
        return Err(format!("{APP_NAME} is running. Close the game and try again."));
    }
    // The same check the window makes before Next, so an unattended run can't fill someone
    // else's folder either.
    if !system::folder_is_ours_or_empty(dir) {
        return Err(format!("{} already has other files in it. Choose an empty or new folder.", dir.display()));
    }
    std::fs::create_dir_all(dir).map_err(|_| format!("Setup can't create the folder {}. Choose another folder.", dir.display()))?;
    let log_path = dir.join("setup-log.txt");
    cx.log = File::create(&log_path).ok();
    cx.st.lock().unwrap().log_path = Some(log_path);
    cx.log(&format!("{APP_NAME} setup log. Install folder: {}", dir.display()));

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
fn run_tool_with(cmd: &mut std::process::Command, cx: &mut Ctx, scrub_keys: bool, mut tick: impl FnMut(&Ctx, &str)) -> Result<Vec<String>, String> {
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
    let mut polls = 0u32;
    let status = loop {
        if let Some(status) = child.try_wait().map_err(|e| e.to_string())? {
            break status;
        }
        if cx.cancelled() {
            match &tree {
                Some(tree) => tree.kill(),
                None => drop(child.kill()),
            }
            let _ = child.wait();
            return Err(CANCELLED.into());
        }
        polls += 1;
        if polls % 5 == 0 {
            let seen = out.lock().unwrap().progress_text();
            tick(cx, &seen);
        }
        std::thread::sleep(Duration::from_millis(200));
    };
    for r in readers {
        let _ = r.join();
    }
    let lines: Vec<String> = std::mem::take(&mut out.lock().unwrap().tail).into();
    for line in &lines {
        cx.log(line);
    }
    if status.success() { Ok(lines) } else { Err(format!("helper exit code {}", status.code().unwrap_or(-1))) }
}

/// What a helper printed, already scrubbed: the last 400 lines (where failures are reported) and
/// every "== <stage>" line import_all.py prints, for progress.
#[derive(Default)]
struct ToolOutput {
    tail: std::collections::VecDeque<String>,
    stages: Vec<String>,
}

impl ToolOutput {
    fn push(&mut self, line: String) {
        if line.starts_with("== ") {
            self.stages.push(line.clone());
        }
        self.tail.push_back(line);
        if self.tail.len() > 400 {
            self.tail.pop_front();
        }
    }
    fn progress_text(&self) -> String {
        self.stages.join("\n")
    }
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
    // mode and no-bytecode are passed as options.
    cmd.args(["-X", "utf8", "-B"]).arg(repo(work).join("rust-prototype").join(script))
        .current_dir(repo(work).join("rust-prototype"))
        .env("PYTHONUTF8", "1")
        .env("PYTHONDONTWRITEBYTECODE", "1");
    cmd
}

fn replace_dir(from: &Path, to: &Path) -> Result<(), String> {
    if !from.is_dir() {
        return Err(format!("expected output missing: {}", from.display()));
    }
    let _ = std::fs::remove_dir_all(to);
    system::copy_dir(from, to).map(|_| ()).map_err(|e| cx_err("copying the imported files", &e.to_string()))
}

fn import_firered(rom: &Rom, dir: &Path, work: &Path, cx: &mut Ctx) -> Result<(), String> {
    let repo = repo(work);
    // The importers read the player's file here (BL-2990: inside the project, not the third-party folder).
    let roms = repo.join("rust-prototype/rom");
    std::fs::create_dir_all(&roms).map_err(|e| e.to_string())?;
    let copy = roms.join("firered_usa.gba");
    std::fs::copy(&rom.path, &copy).map_err(|_| "Your FireRed file can't be read. Is it on a drive that's still connected?".to_string())?;
    let result = (|| {
        cx.activity("Reading battle sprites from your FireRed game", None);
        run_tool(&mut python_cmd(work, "tools/import_battle_art.py"), cx, false)
            .map_err(|e| if e == CANCELLED { e } else { "Setup couldn't read the battle sprites from your FireRed file.".to_string() })?;
        cx.activity("Recording the music from your FireRed game", None);
        run_tool(&mut python_cmd(work, "tools/import_music.py"), cx, false)
            .map_err(|e| if e == CANCELLED { e } else { "Setup couldn't record the music from your FireRed file.".to_string() })?;
        // W-3 (Z1, C1): FireRed's sound effects and fanfares, rendered, and its 388 cries, unpacked, into the music folder's
        // `sound` folder, so the one copy below carries them.
        cx.activity("Recording the sounds and cries from your FireRed game", None);
        run_tool(&mut python_cmd(work, "tools/import_sound.py"), cx, false)
            .map_err(|e| if e == CANCELLED { e } else { "Setup couldn't record the sounds from your FireRed file.".to_string() })?;
        let assets = repo.join("rust-prototype/assets");
        replace_dir(&assets.join("battle"), &dir.join("assets/battle"))?;
        replace_dir(&assets.join("music"), &dir.join("assets/music"))?;
        system::set_config(dir, "music", "1")
    })();
    let _ = std::fs::remove_file(&copy);
    result
}

fn copy_range(nsp: &Path, offset: u64, size: u64, out: &Path, cx: &Ctx, done: &mut u64, total: u64) -> Result<(), String> {
    let mut src = File::open(nsp).map_err(|_| "Your Let's Go file can't be read. Is it on a drive that's still connected?".to_string())?;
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
                "Your Let's Go file can't be read any more. Is it on a drive that's still connected?".to_string()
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

/// Returns the importer's count line for the result, for example "148 of 151 Pokémon added."
fn import_letsgo(lg: &LetsGo, dir: &Path, work: &Path, cx: &mut Ctx) -> Result<String, String> {
    let mut added = String::new();
    let need = letsgo_space(lg);
    if system::free_space(work).is_some_and(|free| free < need) {
        return Err(format!(
            "There isn't enough free disk space. Unpacking Let's Go needs about {} GB while it unpacks; free up some space and try again.",
            need.div_ceil(1 << 30)
        ));
    }
    let lgdir = work.join("letsgo");
    // hactool turns the paths it is given into UTF-16 assuming UTF-8, but Windows hands it the
    // local code page, so any folder with a letter outside English broke it ("Failed to convert
    // ... to UTF-16"). It runs inside lgdir and only ever sees these short relative paths.
    let switch = lgdir.join(".switch");
    std::fs::create_dir_all(&switch).map_err(|e| e.to_string())?;
    let base_nca = lgdir.join("game.nca");
    let update_nca = lgdir.join("update.nca");
    let romfs = lgdir.join("romfs");
    let result = (|| {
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

        cx.activity("Unpacking Let's Go (with its models, a quarter of an hour or more)", Some(0.0));
        // The unpacked game is about the size of the program files copied out of the NSPs, so
        // progress is the data written so far against that (held just below 100% until done).
        let expected = lg.game.program.size.max(1);
        std::fs::copy(&lg.keys.path, switch.join("prod.keys"))
            .map_err(|_| "Your keys file can't be read. Is it on a drive that's still connected?".to_string())?;
        let mut cmd = system::hidden(work.join("importer/hactool/hactool.exe"));
        cmd.args(["-k", ".switch/prod.keys", "-t", "nca", "--romfsdir=romfs"]).env("HOME", ".").env("USERPROFILE", ".");
        if lg.update.is_some() {
            cmd.args(["--basenca=game.nca", "update.nca"]);
        } else {
            cmd.arg("game.nca");
        }
        cmd.current_dir(&lgdir);
        let unpacked = run_tool_with(&mut cmd, cx, true, |cx, _: &str| {
            let written = system::folder_size(&romfs);
            cx.fraction((written as f32 / expected as f32).min(0.99));
        });
        let _ = std::fs::remove_dir_all(&switch);
        let _ = std::fs::remove_file(&base_nca);
        let _ = std::fs::remove_file(&update_nca);
        if unpacked.as_ref().is_err_and(|e| e == CANCELLED) {
            return Err(CANCELLED.into());
        }
        if unpacked.is_err() || !romfs.join("bin/archive").is_dir() {
            return Err("Setup couldn't open your Let's Go game. Check that the keys file comes from a Switch whose system version is at least as new as the game and its update, and that the game files are complete.".into());
        }

        cx.activity("Building Let's Go models: scenery (1 of 6)", Some(0.0));
        let mut cmd = python_cmd(work, "tools/letsgo/import_all.py");
        cmd.arg(&romfs);
        // import_all.py prints "== <script>" as it starts each of its stages.
        let output = run_tool_with(&mut cmd, cx, false, |cx, seen: &str| {
            if let Some((i, name)) = letsgo_stage(seen) {
                // The Pokémon stage is the long one: it prints "pokemon <n>/<total> ..." per kind.
                match pokemon_progress(seen).filter(|_| i == STAGES.len()) {
                    Some((n, total)) => cx.activity(
                        &format!("Building Let's Go models: Pokémon {n} of {total} ({i} of {i})"),
                        Some((i as f32 - 1.0 + n as f32 / total as f32) / STAGES.len() as f32),
                    ),
                    None => cx.activity(&format!("Building Let's Go models: {name} ({i} of {})", STAGES.len()), Some((i - 1) as f32 / STAGES.len() as f32)),
                }
            }
        })
        .map_err(|e| {
            if e == CANCELLED { e } else { "Setup couldn't build the Let's Go models from your game files.".to_string() }
        })?;
        // The count is the importer's last line, so it is read once the importer has ended.
        added = pokemon_count(&output);
        let assets = repo(work).join("rust-prototype/assets");
        replace_dir(&assets.join("letsgo"), &dir.join("assets/letsgo"))?;
        replace_dir(&assets.join("models"), &dir.join("assets/models"))
    })();
    let _ = std::fs::remove_dir_all(&lgdir);
    result.map(|()| added)
}

/// The importer's count from its finished output: its last "pokemon: ..." line, in plain words; empty
/// when it printed none.
fn pokemon_count(output: &[String]) -> String {
    output.iter().rev().find(|l| l.starts_with("pokemon: ")).map_or_else(String::new, |l| pokemon_added(l))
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

/// How far the Pokémon importer is: the last "pokemon <n>/<total> <key>: ..." line it printed.
fn pokemon_progress(output: &str) -> Option<(usize, usize)> {
    let last = output.lines().rev().find(|l| l.starts_with("pokemon ") && l.contains('/'))?;
    let (n, rest) = last["pokemon ".len()..].split_once('/')?;
    let total = rest.split(' ').next()?;
    let (n, total) = (n.parse().ok()?, total.parse().ok()?);
    (total > 0).then_some((n, total))
}

/// The Let's Go import's stages in import_all.py's order, the Pokémon last.
const STAGES: [(&str, &str); 6] = [
    ("import_letsgo_field.py", "scenery"),
    ("import_letsgo_kit.py", "trees, fences and props"),
    ("import_letsgo_rooms.py", "rooms"),
    ("import_letsgo_battle.py", "battle arenas"),
    ("import_letsgo_trainers.py", "people"),
    ("import_letsgo_pokemon.py", "Pokémon"),
];

/// The Let's Go import stage the output has reached: (1-based index, plain name).
fn letsgo_stage(output: &str) -> Option<(usize, &'static str)> {
    let last = output.lines().rev().find(|l| l.starts_with("== "))?;
    STAGES.iter().position(|(script, _)| last.contains(script)).map(|i| (i + 1, STAGES[i].1))
}

fn finish_install(plan: &Plan, cx: &mut Ctx) -> Result<(), String> {
    cx.activity("Adding shortcuts", None);
    let dir = &plan.dir;
    let game = dir.join(GAME_EXE);
    let icon = dir.join(ICON_FILE);
    let setup = dir.join(SETUP_EXE);
    let paths = system::shortcut_paths();
    let start = system::start_menu_dir();
    let desk = system::desktop_dir();
    for lnk in paths {
        let in_start = start.as_ref().is_some_and(|s| lnk.starts_with(s));
        let in_desk = desk.as_ref().is_some_and(|d| lnk.starts_with(d));
        let wanted = (in_start && plan.start_menu) || (in_desk && plan.desktop);
        if !wanted {
            // Only remove our own shortcut (unticked box); one for another copy stays.
            if system::shortcut_points_into(&lnk, dir) {
                let _ = std::fs::remove_file(&lnk);
            }
            continue;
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
    let mut archive = plan.source.open()?;
    let version = payload::version(&mut archive);
    let made = payload::made(&mut archive);
    system::register_uninstall(dir, &version, made, system::folder_size(dir) / 1024).map_err(|e| cx_err("registering the game with Windows", &e))?;
    cx.log("shortcuts and uninstall entry added");
    Ok(())
}

/// Removes the game. `keep_save` keeps config.ini and native-state.json in the folder.
pub fn uninstall(dir: &Path, keep_save: bool) -> Result<(), String> {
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
    if system::installed().is_none_or(|(registered, _)| same_file(&registered, dir) || registered == dir) {
        system::unregister_uninstall();
    }
    sweep_leftovers();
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
pub fn sweep_leftovers() {
    let temp = std::env::temp_dir();
    let _ = std::fs::remove_dir_all(temp.join(format!("{APP_NAME} setup")));
    if let Some((dir, _)) = system::installed() {
        let _ = std::fs::remove_dir_all(dir.join(".setup-work"));
    }
    // A work folder next to an install that never got registered (setup died first).
    if let Ok(noted) = std::fs::read_to_string(work_note()) {
        let noted = PathBuf::from(noted.trim());
        if noted.file_name().is_some_and(|n| n == ".setup-work") {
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
    /// 0.4.0 release review, finding 8: the importer prints its count as its very last line and
    /// exits; the count must still reach the result and the import note. A real helper process prints
    /// a stage line, then the count, then ends at once.
    #[test]
    fn the_count_printed_last_is_read_after_the_tool_ends() {
        let st: super::Shared = Default::default();
        let cancel = std::sync::atomic::AtomicBool::new(false);
        let repaint = || {};
        let mut cx = super::Ctx { st: &st, cancel: &cancel, repaint: &repaint, log: None };
        let mut cmd = crate::system::hidden("cmd");
        cmd.args(["/C", "echo == import_letsgo_pokemon.py & echo pokemon: 130 of 151 Pokemon added (not added: mr_mime, ditto); 1.0 MB of models; 1 s"]);
        let mut ticks_saw_count = false;
        let output = super::run_tool_with(&mut cmd, &mut cx, false, |_, seen| ticks_saw_count |= seen.contains("pokemon: ")).unwrap();
        assert_eq!(output.last().map(String::as_str), Some("pokemon: 130 of 151 Pokemon added (not added: mr_mime, ditto); 1.0 MB of models; 1 s"));
        assert_eq!(super::pokemon_count(&output), "130 of 151 Pokémon added. Not added: Mr Mime, Ditto.");
        // The ticks only ever see stage lines: the count can't come from them.
        assert!(!ticks_saw_count);
        assert_eq!(super::pokemon_count(&["== x".to_string()]), "");
    }

    use super::*;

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

    #[test]
    fn lets_go_build_stage_is_read_from_the_importer_output() {
        assert_eq!(letsgo_stage(""), None);
        assert_eq!(letsgo_stage("model manifest: 16 keys\n== import_letsgo_field.py C:/romfs out\nPAL...\n"), Some((1, "scenery")));
        let later = "== import_letsgo_field.py r o\n...\n== import_letsgo_kit.py r o\n== import_letsgo_battle.py r o\nbattle ok\n";
        assert_eq!(letsgo_stage(later), Some((4, "battle arenas")));
        assert_eq!(letsgo_stage("== import_letsgo_pokemon.py r\n"), Some((6, "Pokémon")));
        assert_eq!(letsgo_stage("== import_letsgo_rooms.py r o\n"), Some((3, "rooms")));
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
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_panic_in_the_work_finishes_the_job_with_a_message() {
        // BL-2936: the job used to stay unfinished for ever, and a window-less run waited at no CPU.
        let dir = std::env::temp_dir().join("fr3d-setup-test").join("panic-test");
        let source = Source::locate(Some(dir.join("none.zip"))).unwrap();
        let plan = Plan { dir, start_menu: false, desktop: false, rom: None, letsgo: None, fullscreen: None, source };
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

    #[test]
    fn key_material_never_reaches_the_log() {
        assert_eq!(scrub("Failed to match key \"titlekek_00\", (value \"00112233445566778899aabbccddeeff\")"), "[line hidden]");
        assert_eq!(scrub("key = 00112233445566778899aabbccddeeff ok"), "key = [hidden] ok");
        assert_eq!(scrub("Saving romfs/bin/archive/field/x.gfpak"), "Saving romfs/bin/archive/field/x.gfpak");
        assert_eq!(scrub("Rights ID: 0100187003a36000000000000000000a"), "Rights ID: [hidden]");
        assert_eq!(scrub("size 1234 cafe"), "size 1234 cafe");
    }
}

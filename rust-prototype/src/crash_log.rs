//! `crash-log.txt` beside the saves: one entry for each panic and each lost graphics device, so a game that closed by itself leaves a trace.
//! A Rust panic in a windowed game prints to a standard error nobody sees, and a lost device is told to nobody (gpu_watch); here both are
//! written to a file that stays: the time (UTC), the version, the thread, the message and where it came from, a backtrace, the map the
//! player was on and the last lines of the input trail (`input-trail.txt`, beside it). The file keeps the last ten entries. Writing never
//! fails the game: every error here is dropped.
use std::path::{Path, PathBuf};
use std::sync::Mutex;

pub const FILE: &str = "crash-log.txt";
/// How many entries the file keeps.
pub const KEEP: usize = 10;
/// How many of the input trail's last lines an entry carries.
pub const TRAIL_LINES: usize = 20;
const SEPARATOR: &str = "==== crash-log entry ====";

/// How many of the game's last log lines an entry carries.
pub const LOG_LINES: usize = 50;

struct Context {
    map: String,
    dir: Option<PathBuf>,
    /// The commit the game was built from (build.rs's stamp) and the import recipes on disk, for every entry.
    commit: String,
    recipes: String,
    /// Where the game's last log lines come from (set by the game once its log exists).
    log_tail: Option<fn(usize) -> Vec<String>>,
}
static CONTEXT: Mutex<Context> = Mutex::new(Context { map: String::new(), dir: None, commit: String::new(), recipes: String::new(), log_tail: None });

fn context() -> std::sync::MutexGuard<'static, Context> {
    CONTEXT.lock().unwrap_or_else(|e| e.into_inner())
}

/// The folder the log is written to (the game's own, beside the saves and `config.ini`).
pub fn set_dir(dir: &Path) {
    context().dir = Some(dir.to_path_buf());
}

/// What every entry says about the build: its commit and the recipe each import group is at on this PC ("none" without imports).
pub fn set_build(commit: &str, recipes: &str) {
    let mut c = context();
    c.commit = commit.to_string();
    c.recipes = recipes.to_string();
}

/// The source of the game's last log lines (the game's own log, report.rs), read when an entry is written.
pub fn set_log_source(source: fn(usize) -> Vec<String>) {
    context().log_tail = Some(source);
}

/// The map the player is on now, for the next entry (set by a system each time it changes).
pub fn set_map(map: &str) {
    let mut c = context();
    if c.map != map {
        c.map = map.to_string();
    }
}

fn folder() -> Option<PathBuf> {
    context().dir.clone().or_else(|| std::env::current_exe().ok().and_then(|p| p.parent().map(Path::to_path_buf)))
}

/// "YYYY-MM-DD HH:MM:SS.mmm" in UTC, from the system clock.
pub fn utc_now() -> String {
    let d = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default();
    let (secs, millis) = (d.as_secs(), d.subsec_millis());
    let days = (secs / 86_400) as i64;
    let rem = secs % 86_400;
    // Days since 1970-01-01 to a civil date (Howard Hinnant's algorithm).
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    format!("{year:04}-{month:02}-{day:02} {:02}:{:02}:{:02}.{millis:03}", rem / 3600, rem % 3600 / 60, rem % 60)
}

/// One entry's text.
#[allow(clippy::too_many_arguments)]
pub fn entry(time: &str, version: &str, build: (&str, &str), kind: &str, thread: &str, message: &str, location: &str, backtrace: &str, map: &str, trail: &[String], log: &[String]) -> String {
    let (commit, recipes) = build;
    let mut out = format!("{SEPARATOR}\ntime (UTC): {time}\nversion: {version}\ncommit: {commit}\nrecipes on disk: {recipes}\nkind: {kind}\nthread: {thread}\nmessage: {message}\nlocation: {location}\nmap: {map}\n");
    out.push_str(&format!("input trail (last {} lines):\n", trail.len()));
    for l in trail {
        out.push_str("  ");
        out.push_str(l);
        out.push('\n');
    }
    out.push_str(&format!("the game's last log lines ({}):\n", log.len()));
    for l in log {
        out.push_str("  ");
        out.push_str(l);
        out.push('\n');
    }
    out.push_str("backtrace:\n");
    out.push_str(backtrace.trim_end());
    out.push('\n');
    out
}

/// `existing` with `new` after it, keeping the last `keep` entries.
pub fn keep_last(existing: &str, new: &str, keep: usize) -> String {
    keep_last_by(SEPARATOR, existing, new, keep)
}

fn keep_last_by(separator: &str, existing: &str, new: &str, keep: usize) -> String {
    let mut entries: Vec<&str> = existing.split(separator).filter(|e| !e.trim().is_empty()).collect();
    entries.push(new.trim_start_matches(separator));
    let from = entries.len().saturating_sub(keep);
    entries[from..].iter().map(|e| format!("{separator}{e}")).collect::<Vec<_>>().concat()
}

/// The file of a start's phase times (title_gate.rs), beside the crash log: the last `START_KEEP` starts stay.
pub const START_FILE: &str = "startup-log.txt";
pub const START_KEEP: usize = 10;
const START_SEPARATOR: &str = "==== start ====";

/// `existing` (the file's text) with one start's lines after it, keeping the last `START_KEEP` starts.
pub fn start_entries(existing: &str, time: &str, lines: &[String]) -> String {
    let entry = format!("
{time} version {}
{}
", env!("CARGO_PKG_VERSION"), lines.join("
"));
    keep_last_by(START_SEPARATOR, existing, &entry, START_KEEP)
}

/// Writes one start's lines into the game's folder (`startup-log.txt`). Errors are dropped.
pub fn record_start(lines: &[String]) {
    if let Some(dir) = folder() {
        let path = dir.join(START_FILE);
        let old = std::fs::read_to_string(&path).unwrap_or_default();
        let _ = std::fs::write(&path, start_entries(&old, &utc_now(), lines));
    }
}

/// The last `n` lines of a text file ("" lines at the end dropped); none when it is not there.
pub fn tail_lines(path: &Path, n: usize) -> Vec<String> {
    let Ok(text) = std::fs::read_to_string(path) else { return Vec::new() };
    let lines: Vec<&str> = text.lines().filter(|l| !l.trim().is_empty()).collect();
    lines[lines.len().saturating_sub(n)..].iter().map(|l| (*l).to_string()).collect()
}

/// Writes one entry into `dir`'s `crash-log.txt` (the last `KEEP` entries stay), with this run's last log lines. Errors are dropped.
pub fn record_in(dir: &Path, kind: &str, thread: &str, message: &str, location: &str) {
    let log_tail = context().log_tail;
    let log = log_tail.map(|f| f(LOG_LINES)).unwrap_or_default();
    record_in_with_log(dir, kind, thread, message, location, &log);
    if kind == "panic" {
        // The panic is how this run ends: its log lines are kept for the next start, which writes the "closed unexpectedly" entry of the run it finds
        // (the new start's own lines are not the crashed run's).
        let _ = std::fs::write(dir.join(SAVED_LOG), log.join("\n"));
    }
}

/// `record_in` with the log lines given (those of the run that ended, not of this one).
pub fn record_in_with_log(dir: &Path, kind: &str, thread: &str, message: &str, location: &str, log: &[String]) {
    let backtrace = std::backtrace::Backtrace::force_capture().to_string();
    let (map, commit, recipes) = {
        let c = context();
        (c.map.clone(), c.commit.clone(), c.recipes.clone())
    };
    let trail = tail_lines(&dir.join("input-trail.txt"), TRAIL_LINES);
    let commit = if commit.is_empty() { "unknown" } else { &commit };
    let recipes = if recipes.is_empty() { "unknown" } else { &recipes };
    let text = entry(&utc_now(), env!("CARGO_PKG_VERSION"), (commit, recipes), kind, thread, message, location, &backtrace, &map, &trail, log);
    let path = dir.join(FILE);
    let old = std::fs::read_to_string(&path).unwrap_or_default();
    let _ = std::fs::write(&path, keep_last(&old, &text, KEEP));
}

/// The log lines a run that panicked kept for the next start (its own last lines at the panic).
pub const SAVED_LOG: &str = ".fr3d-last-log";

/// At the start: the log lines the last run's panic kept (none when it did not panic: a kill or an overflow runs no hook); the file goes.
pub fn take_saved_log(dir: &Path) -> Vec<String> {
    let text = std::fs::read_to_string(dir.join(SAVED_LOG)).unwrap_or_default();
    let _ = std::fs::remove_file(dir.join(SAVED_LOG));
    text.lines().map(str::to_string).collect()
}

/// An entry for the run that ended before this start, with the lines that run kept.
pub fn record_with_log(kind: &str, message: &str, log: &[String]) {
    if let Some(dir) = folder() {
        let thread = std::thread::current();
        record_in_with_log(&dir, kind, thread.name().unwrap_or("unnamed"), message, "", log);
    }
}

/// The marker a running game keeps in its folder: written at the start, removed when the game ends by itself. A stack overflow, an abort,
/// a kill or a power loss cannot run any hook; the marker still there at the next start is how the game notices (BL piece panic-to-crash-log).
pub const RUNNING: &str = ".fr3d-running";

/// Whether process `pid` is running now.
#[cfg(windows)]
pub fn process_alive(pid: u32) -> bool {
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn OpenProcess(access: u32, inherit: i32, pid: u32) -> *mut core::ffi::c_void;
        fn GetExitCodeProcess(process: *mut core::ffi::c_void, code: *mut u32) -> i32;
        fn CloseHandle(handle: *mut core::ffi::c_void) -> i32;
    }
    const PROCESS_QUERY_LIMITED_INFORMATION: u32 = 0x1000;
    const STILL_ACTIVE: u32 = 259;
    // SAFETY: plain kernel32 calls on a handle this function opens and closes.
    unsafe {
        let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if handle.is_null() {
            return false;
        }
        let mut code = 0u32;
        let ok = GetExitCodeProcess(handle, &mut code) != 0;
        CloseHandle(handle);
        ok && code == STILL_ACTIVE
    }
}
#[cfg(not(windows))]
pub fn process_alive(pid: u32) -> bool {
    Path::new(&format!("/proc/{pid}")).exists()
}

/// The pid a marker's text names (`pid <n> <time> version <v>`).
fn marker_pid(text: &str) -> Option<u32> {
    text.strip_prefix("pid ")?.split_whitespace().next()?.parse().ok()
}

/// At the start: the marker the last run left (its time and version) when that run is gone and did not end cleanly; then this run's own marker is
/// written (pid and time). A marker whose process is still running belongs to a first copy of the game: this start is not a crash, writes no marker of
/// its own (the first copy's stays) and finds nothing.
pub fn mark_running(dir: &Path, now: &str) -> Option<String> {
    mark_running_as(dir, now, std::process::id(), &process_alive)
}

/// `mark_running` for a process `pid` and a way to ask whether another is alive (a test's).
pub fn mark_running_as(dir: &Path, now: &str, pid: u32, alive: &dyn Fn(u32) -> bool) -> Option<String> {
    let path = dir.join(RUNNING);
    let before = std::fs::read_to_string(&path).ok().map(|t| t.trim().to_string()).filter(|t| !t.is_empty());
    if let Some(text) = &before {
        if marker_pid(text).is_some_and(|other| other != pid && alive(other)) {
            return None;
        }
    }
    let _ = std::fs::write(&path, format!("pid {pid} {now} version {}", env!("CARGO_PKG_VERSION")));
    before
}

/// The game ends by itself: its own marker goes (another copy's stays).
pub fn clear_running(dir: &Path) {
    let path = dir.join(RUNNING);
    let mine = std::fs::read_to_string(&path).ok().and_then(|t| marker_pid(&t)).is_none_or(|p| p == std::process::id());
    if mine {
        let _ = std::fs::remove_file(path);
    }
}

/// The last `n` entries of the crash log in `dir`, as one text (what REPORT A PROBLEM puts on the clipboard); empty without a log.
pub fn latest_entries(dir: &Path, n: usize) -> String {
    let text = std::fs::read_to_string(dir.join(FILE)).unwrap_or_default();
    let entries: Vec<&str> = text.split(SEPARATOR).filter(|e| !e.trim().is_empty()).collect();
    entries[entries.len().saturating_sub(n)..].iter().map(|e| format!("{SEPARATOR}{e}")).collect()
}

/// An entry in the game's own folder (a lost device).
pub fn record(kind: &str, message: &str) {
    if let Some(dir) = folder() {
        let thread = std::thread::current();
        record_in(&dir, kind, thread.name().unwrap_or("unnamed"), message, "");
    }
}

/// An entry for a panic, from a panic hook: the thread, the message and the place.
pub fn record_panic_in(dir: &Path, info: &std::panic::PanicHookInfo<'_>) {
    let payload = info.payload();
    let message = payload.downcast_ref::<&str>().map(|s| (*s).to_string()).or_else(|| payload.downcast_ref::<String>().cloned()).unwrap_or_else(|| "(no text)".into());
    let location = info.location().map(|l| format!("{}:{}:{}", l.file(), l.line(), l.column())).unwrap_or_default();
    let thread = std::thread::current();
    record_in(dir, "panic", thread.name().unwrap_or("unnamed"), &message, &location);
}

/// The panic hook's call: an entry in the game's own folder.
pub fn record_panic(info: &std::panic::PanicHookInfo<'_>) {
    if let Some(dir) = folder() {
        record_panic_in(&dir, info);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A panic in a run (here a forced one, caught) writes one entry with its message, place, thread, backtrace, map and the input trail's
    /// last lines; the file keeps the last ten entries.
    #[test]
    fn a_forced_panic_writes_one_entry_and_the_file_keeps_ten() {
        let dir = std::env::temp_dir().join(format!("fr3d-crash-log-{}", crate::test_run_id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let trail: String = (0..30).map(|i| format!("12:00:{i:02} key {i}\n")).collect();
        std::fs::write(dir.join("input-trail.txt"), trail).unwrap();
        set_map("PalletTown");
        // The hook is the whole process's: a test on another thread that panics meanwhile (a should_panic test) goes to the hook there was,
        // never into this file, where its entry and this one would be written at the same time and one of them lost.
        let me = std::thread::current().id();
        let prior = std::sync::Arc::new(std::panic::take_hook());
        let others = prior.clone();
        let there = dir.clone();
        std::panic::set_hook(Box::new(move |info| if std::thread::current().id() == me { record_panic_in(&there, info) } else { (**others)(info) }));
        let caught = std::panic::catch_unwind(|| panic!("forced-by-the-crash-log-test"));
        std::panic::set_hook(Box::new(move |info| (**prior)(info)));
        assert!(caught.is_err());
        let text = std::fs::read_to_string(dir.join(FILE)).unwrap();
        let ours: Vec<&str> = text.split(SEPARATOR).filter(|e| e.contains("forced-by-the-crash-log-test")).collect();
        assert_eq!(ours.len(), 1, "{text}");
        let e = ours[0];
        for want in ["time (UTC): 20", "version: ", "kind: panic", "thread: ", "message: forced-by-the-crash-log-test", "crash_log.rs", "map: PalletTown", "backtrace:", "key 29", "key 10"] {
            assert!(e.contains(want), "{want:?} not in {e}");
        }
        assert!(!e.contains("key 9\n"), "only the last {TRAIL_LINES} trail lines");
        // The eleventh entry pushes the first out.
        for i in 0..12 {
            record_in(&dir, "device lost", "main", &format!("entry {i}"), "");
        }
        let text = std::fs::read_to_string(dir.join(FILE)).unwrap();
        assert_eq!(text.matches(SEPARATOR).count(), KEEP);
        assert!(text.contains("entry 11") && !text.contains("entry 1\n") && !text.contains("forced-by-the-crash-log-test"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The running marker: a first start finds none; a start after a run that is gone and never cleared it finds the last run's; a clean end clears it;
    /// a marker whose process is still running (a second copy started beside the first) is no crash, and leaves the first copy's marker.
    #[test]
    fn a_marker_is_a_crash_only_when_its_process_is_gone() {
        let dir = std::env::temp_dir().join(format!("fr3d-running-marker-{}", crate::test_run_id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let gone = |_: u32| false;
        let there = |p: u32| p == 111;
        assert_eq!(mark_running_as(&dir, "2026-12-07 10:00:00", 111, &gone), None, "a first start finds no marker");
        // A second copy while process 111 runs: no crash, and the first copy's marker is not overwritten.
        assert_eq!(mark_running_as(&dir, "2026-12-07 10:05:00", 222, &there), None, "the first copy is running: not a crash");
        assert!(std::fs::read_to_string(dir.join(RUNNING)).unwrap().starts_with("pid 111 "), "the first copy's marker stays");
        // The first copy was killed; a third start finds its marker.
        let found = mark_running_as(&dir, "2026-12-07 12:00:00", 333, &gone).expect("the marker of the run that is gone");
        assert!(found.starts_with("pid 111 2026-12-07 10:00:00") && found.contains("version"), "{found}");
        assert!(std::fs::read_to_string(dir.join(RUNNING)).unwrap().starts_with("pid 333 "), "this run's own marker is written");
        // A clean end by a copy that does not own the marker leaves it; the owner's removes it (here the real pid owns it).
        std::fs::write(dir.join(RUNNING), "pid 4294967 2026-12-07 12:00:00 version x").unwrap();
        clear_running(&dir);
        assert!(dir.join(RUNNING).exists(), "another process's marker stays");
        std::fs::write(dir.join(RUNNING), format!("pid {} 2026-12-07 12:00:00 version x", std::process::id())).unwrap();
        clear_running(&dir);
        assert!(!dir.join(RUNNING).exists(), "a clean end removes its own");
        assert_eq!(mark_running_as(&dir, "2026-12-07 13:00:00", 444, &gone), None);
        assert!(process_alive(std::process::id()), "this process is alive");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A panic keeps its log lines for the next start, which writes the entry of the run that ended with them (not the new start's own).
    #[test]
    fn the_run_that_ended_keeps_its_own_log_lines() {
        let dir = std::env::temp_dir().join(format!("fr3d-saved-log-{}", crate::test_run_id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        assert!(take_saved_log(&dir).is_empty(), "no panic: nothing kept");
        std::fs::write(dir.join(SAVED_LOG), "crashed line 1\ncrashed line 2").unwrap();
        let kept = take_saved_log(&dir);
        assert_eq!(kept, ["crashed line 1", "crashed line 2"]);
        assert!(!dir.join(SAVED_LOG).exists() && take_saved_log(&dir).is_empty(), "read once");
        record_in_with_log(&dir, "closed unexpectedly", "main", "the last start did not end", "", &kept);
        let text = latest_entries(&dir, 1);
        assert!(text.contains("crashed line 2"), "{text}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// An entry names the version, the commit, the recipes on disk and the game's last log lines (here a fixed source).
    #[test]
    fn an_entry_carries_the_build_and_the_last_log_lines() {
        fn lines(n: usize) -> Vec<String> {
            (0..80).map(|i| format!("log line {i}")).skip(80 - n).collect()
        }
        let dir = std::env::temp_dir().join(format!("fr3d-crash-build-{}", crate::test_run_id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        set_build("0123abcd-commit", "firered=3, letsgo=7");
        set_log_source(lines);
        record_in(&dir, "closed unexpectedly", "main", "the last start did not end", "");
        let text = latest_entries(&dir, 1);
        for want in ["version: ", "commit: 0123abcd-commit", "recipes on disk: firered=3, letsgo=7", "(50):", "log line 79", "log line 30"] {
            assert!(text.contains(want), "{want:?} not in {text}");
        }
        assert!(!text.contains("log line 29\n"), "only the last {LOG_LINES} lines");
        let _ = std::fs::remove_dir_all(&dir);
    }
}

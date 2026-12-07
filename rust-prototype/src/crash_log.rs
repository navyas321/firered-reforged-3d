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

struct Context {
    map: String,
    dir: Option<PathBuf>,
}
static CONTEXT: Mutex<Context> = Mutex::new(Context { map: String::new(), dir: None });

fn context() -> std::sync::MutexGuard<'static, Context> {
    CONTEXT.lock().unwrap_or_else(|e| e.into_inner())
}

/// The folder the log is written to (the game's own, beside the saves and `config.ini`).
pub fn set_dir(dir: &Path) {
    context().dir = Some(dir.to_path_buf());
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
pub fn entry(time: &str, version: &str, kind: &str, thread: &str, message: &str, location: &str, backtrace: &str, map: &str, trail: &[String]) -> String {
    let mut out = format!("{SEPARATOR}\ntime (UTC): {time}\nversion: {version}\nkind: {kind}\nthread: {thread}\nmessage: {message}\nlocation: {location}\nmap: {map}\n");
    out.push_str(&format!("input trail (last {} lines):\n", trail.len()));
    for l in trail {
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

/// Writes one entry into `dir`'s `crash-log.txt` (the last `KEEP` entries stay). Errors are dropped.
pub fn record_in(dir: &Path, kind: &str, thread: &str, message: &str, location: &str) {
    let backtrace = std::backtrace::Backtrace::force_capture().to_string();
    let map = context().map.clone();
    let trail = tail_lines(&dir.join("input-trail.txt"), TRAIL_LINES);
    let text = entry(&utc_now(), env!("CARGO_PKG_VERSION"), kind, thread, message, location, &backtrace, &map, &trail);
    let path = dir.join(FILE);
    let old = std::fs::read_to_string(&path).unwrap_or_default();
    let _ = std::fs::write(&path, keep_last(&old, &text, KEEP));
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
        let dir = std::env::temp_dir().join(format!("fr3d-crash-log-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let trail: String = (0..30).map(|i| format!("12:00:{i:02} key {i}\n")).collect();
        std::fs::write(dir.join("input-trail.txt"), trail).unwrap();
        set_map("PalletTown");
        let prior = std::panic::take_hook();
        let there = dir.clone();
        std::panic::set_hook(Box::new(move |info| record_panic_in(&there, info)));
        let caught = std::panic::catch_unwind(|| panic!("forced-by-the-crash-log-test"));
        std::panic::set_hook(prior);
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
}

//! BL-3107: while Setup installs or updates the game, it keeps a marker in the game's folder (Setup's
//! system::UPDATING, the same name), holding the time it began. A game started then would run on files being
//! replaced, so it says so in one line and closes instead. Setup removes the marker when it ends, done or failed;
//! a marker older than an hour is from a Setup that was stopped and is ignored. A test run never stops here: a
//! marker left in a run's folder must not fail a smoke.
use std::path::Path;

/// The marker's name in the game's folder (Setup's system::UPDATING).
pub const UPDATING: &str = ".fr3d-updating";
/// The one line the game says (BL-3107).
pub const LINE: &str = "Setup is updating the game. Start it again in a moment.";
/// How long a marker counts: an hour.
const FRESH_SECS: u64 = 3600;

/// Whether Setup is at work in `dir` at `now` (seconds since 1970): its marker is there and under an hour old, by
/// the time written in it, else by the file's own time. A time more than an hour ahead is not believed.
pub fn updating(dir: &Path, now: u64) -> bool {
    let path = dir.join(UPDATING);
    let Ok(meta) = std::fs::metadata(&path) else { return false };
    let written = std::fs::read_to_string(&path).ok().and_then(|t| t.trim().parse::<u64>().ok());
    let file_time = || meta.modified().ok()?.duration_since(std::time::UNIX_EPOCH).ok().map(|d| d.as_secs());
    written.or_else(file_time).is_some_and(|at| now.saturating_sub(at) < FRESH_SECS && at <= now.saturating_add(FRESH_SECS))
}

/// At the very start, before any window: true when the game must close now (it has said why). A test run never
/// stops here.
pub fn stop_if_updating(dir: &Path, test_run: bool) -> bool {
    if test_run {
        return false;
    }
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
    if !updating(dir, now) {
        return false;
    }
    say(LINE);
    true
}

/// How long the message stays (guess A-143, planning session): it closes by itself, as everything in the game
/// must work with a controller alone; OK, Enter and Esc close it sooner.
pub const SHOW_MS: u32 = 8000;
/// The call that closes by itself (user32, present since Windows XP though not documented); plain MessageBoxW
/// (which waits for a press) only where it is missing.
pub const TIMED_CALL: &str = "MessageBoxTimeoutW";

#[cfg(windows)]
mod user32 {
    unsafe extern "system" {
        pub fn MessageBoxW(hwnd: *mut core::ffi::c_void, text: *const u16, caption: *const u16, kind: u32) -> i32;
        pub fn GetModuleHandleW(name: *const u16) -> *mut core::ffi::c_void;
        pub fn LoadLibraryW(name: *const u16) -> *mut core::ffi::c_void;
        pub fn GetProcAddress(module: *mut core::ffi::c_void, name: *const u8) -> *mut core::ffi::c_void;
    }
    pub type Timed = unsafe extern "system" fn(*mut core::ffi::c_void, *const u16, *const u16, u32, u16, u32) -> i32;
    pub fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }
    /// user32's MessageBoxTimeoutW, if this Windows has it (found by name; nothing is shown).
    pub fn timed() -> Option<Timed> {
        let dll = wide("user32.dll");
        let name = format!("{}\0", super::TIMED_CALL);
        // SAFETY: NUL-terminated names; a found address has MessageBoxTimeoutW's documented-by-use signature.
        unsafe {
            let mut module = GetModuleHandleW(dll.as_ptr());
            if module.is_null() {
                module = LoadLibraryW(dll.as_ptr());
            }
            if module.is_null() {
                return None;
            }
            let f = GetProcAddress(module, name.as_ptr());
            (!f.is_null()).then(|| std::mem::transmute::<*mut core::ffi::c_void, Timed>(f))
        }
    }
}

/// The line in a small Windows message box that closes by itself after SHOW_MS (A-143): the game's own window is
/// not made, as its files may be half replaced.
#[cfg(windows)]
fn say(line: &str) {
    let (text, caption) = (user32::wide(line), user32::wide("FireRed Reforged 3D"));
    const MB_OK_ICONINFORMATION: u32 = 0x40;
    // SAFETY: both strings are NUL-terminated UTF-16 that outlive the call; no owner window.
    unsafe {
        match user32::timed() {
            Some(timed) => {
                timed(std::ptr::null_mut(), text.as_ptr(), caption.as_ptr(), MB_OK_ICONINFORMATION, 0, SHOW_MS);
            }
            None => {
                user32::MessageBoxW(std::ptr::null_mut(), text.as_ptr(), caption.as_ptr(), MB_OK_ICONINFORMATION);
            }
        }
    }
}
#[cfg(not(windows))]
fn say(line: &str) {
    eprintln!("{line}");
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folder(name: &str) -> firered_native_prototype::TestPath {
        let dir = firered_native_prototype::TestPath::new(format!("fr3d-marker-{name}-{}", firered_native_prototype::test_run_id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    /// BL-3107: no marker, no stop; a marker of a minute ago stops; one of over an hour ago (a stopped Setup) and
    /// one far in the future do not; a marker without a time is judged by the file's own time.
    #[test]
    fn a_marker_under_an_hour_old_means_setup_is_at_work() {
        let dir = folder("age");
        let now = 1_800_000_000;
        assert!(!updating(&dir, now), "no marker");
        std::fs::write(dir.join(UPDATING), (now - 60).to_string()).unwrap();
        assert!(updating(&dir, now));
        std::fs::write(dir.join(UPDATING), (now - 3600).to_string()).unwrap();
        assert!(!updating(&dir, now), "an hour old: a Setup that was stopped");
        std::fs::write(dir.join(UPDATING), (now + 7200).to_string()).unwrap();
        assert!(!updating(&dir, now), "a time far ahead is not believed");
        std::fs::write(dir.join(UPDATING), "not a time").unwrap();
        let real_now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs();
        assert!(updating(&dir, real_now), "the file's own time, just written");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The Workhorse's review: a test run is never stopped by a marker (one left in a run's folder must not fail a
    /// smoke), and the name is Setup's.
    #[test]
    fn a_test_run_never_stops_on_a_marker() {
        let dir = folder("test-run");
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs();
        std::fs::write(dir.join(UPDATING), now.to_string()).unwrap();
        assert!(updating(&dir, now));
        assert!(!stop_if_updating(&dir, true), "a test run goes on");
        let setup = std::fs::read_to_string(std::path::Path::new(firered_native_prototype::REPO_ROOT).join("installer/src/system.rs")).unwrap();
        assert!(setup.contains(&format!("pub const UPDATING: &str = \"{UPDATING}\";")), "the same name as Setup's");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A-143: the box closes by itself after eight seconds, through user32's MessageBoxTimeoutW, found on this
    /// Windows (by name only: no box is opened); the line is BL-3107's.
    #[cfg(windows)]
    #[test]
    fn the_message_closes_by_itself() {
        assert_eq!((TIMED_CALL, SHOW_MS), ("MessageBoxTimeoutW", 8000));
        assert!(user32::timed().is_some(), "MessageBoxTimeoutW is found in user32");
        assert_eq!(LINE, "Setup is updating the game. Start it again in a moment.");
    }
}

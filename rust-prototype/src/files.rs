//! The three files (BL-3014 T1, design `LAUNCHER-title-and-files.md` section 4). No screen yet: the launcher
//! (T2) is built on these.
//!
//! - FILE 1 is today's save, under today's names (`native-state.json`, its autosave and copies), so a 0.5.0 save
//!   is FILE 1 with no step that could fail. FILE 2 and FILE 3 are `native-state-2.json` and
//!   `native-state-3.json`, each with its own autosave and earlier copies.
//! - The file played last is one line (`last=2`) in `native-files.ini`; missing, or naming an empty file, the
//!   newest file by its save time is used.
//! - The game never deletes a file. REMOVE and PUT BACK move files to "earlier copies"
//!   (`<file>.<kind>-<time>.bak`), as NEW GAME (a reset) and an unreadable save already did.
// Used by the launcher (T2); until then only by its tests.
#![allow(dead_code)]
use firered_native_prototype::World;
use std::path::{Path, PathBuf};

/// How many files there are.
pub(super) const FILES: usize = 3;
const LAST: &str = "native-files.ini";

/// FILE `n` (1 to 3) in the folder `base`.
pub(super) fn path(base: &Path, n: usize) -> PathBuf {
    if n == 1 { base.join("native-state.json") } else { base.join(format!("native-state-{n}.json")) }
}

fn stem(file: &Path) -> String {
    file.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default()
}

/// What a file's card shows (design section 3, LOAD GAME).
#[derive(Clone, Debug, PartialEq)]
pub(super) enum Card {
    Empty,
    /// "This file can't be read."
    Unreadable,
    /// "Made by a newer version of the game."
    Newer,
    Game(Summary),
}

#[derive(Clone, Debug, PartialEq)]
pub(super) struct Summary {
    pub place: String,
    pub saved_at: u64,
    pub play_seconds: u64,
    pub badges: usize,
    pub pokedex: usize,
    /// The team's kinds, in party order.
    pub team: Vec<u16>,
}

/// The card of FILE `n`. Reading a file never changes it.
pub(super) fn card(base: &Path, n: usize, world: &World) -> Card {
    let file = path(base, n);
    let Ok(bytes) = std::fs::read(&file) else { return Card::Empty };
    let format = serde_json::from_slice::<serde_json::Value>(&bytes).ok().and_then(|v| v.get("save_format").and_then(|f| f.as_u64()));
    if format.is_some_and(|f| f > u64::from(super::persistence::SAVE_FORMAT)) {
        return Card::Newer;
    }
    let data = firered_native_prototype::core::Data::source();
    match super::persistence::read_summary(&file, &data, world) {
        Ok(s) => Card::Game(s),
        Err(_) => Card::Unreadable,
    }
}

/// The file played last: `native-files.ini`'s line when it names a file that exists, else the newest file by its
/// save time, else none (no file at all).
pub(super) fn last_played(base: &Path, world: &World) -> Option<usize> {
    let line = std::fs::read_to_string(base.join(LAST)).unwrap_or_default();
    let named = line.lines().find_map(|l| l.trim().strip_prefix("last=")).and_then(|n| n.trim().parse::<usize>().ok());
    if let Some(n) = named.filter(|n| (1..=FILES).contains(n) && path(base, *n).exists()) {
        return Some(n);
    }
    (1..=FILES)
        .filter(|n| path(base, *n).exists())
        // The save's own time first; within one second, the file written last.
        .max_by_key(|n| {
            let written = std::fs::metadata(path(base, *n)).and_then(|m| m.modified()).ok();
            match card(base, *n, world) {
                Card::Game(s) => (s.saved_at, written, std::cmp::Reverse(*n)),
                _ => (0, written, std::cmp::Reverse(*n)),
            }
        })
}

/// Remember the file in play.
pub(super) fn set_last_played(base: &Path, n: usize) -> Result<(), String> {
    std::fs::write(base.join(LAST), format!("last={n}\n")).map_err(|e| e.to_string())
}

/// One of a file's earlier copies.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Copy {
    pub path: PathBuf,
    /// What made it, in the list's words.
    pub why: &'static str,
    /// Seconds since 1970 (from its name, else its file time).
    pub at: u64,
}

/// A file's earlier copies, newest first. The copy kept on every save (`<file>.bak`) is not one: it is
/// replaced each time.
pub(super) fn earlier_copies(file: &Path) -> Vec<Copy> {
    let dir = file.parent().unwrap_or(Path::new("."));
    let prefix = format!("{}.", stem(file));
    let Ok(entries) = std::fs::read_dir(dir) else { return Vec::new() };
    let mut copies: Vec<Copy> = entries
        .flatten()
        .filter_map(|e| {
            let name = e.file_name().to_string_lossy().into_owned();
            let middle = name.strip_prefix(&prefix)?.strip_suffix(".bak")?;
            if middle.is_empty() {
                return None;
            }
            let (kind, time) = middle.rsplit_once('-').unwrap_or((middle, ""));
            let why = match kind {
                "format1" => "Kept before an update",
                "unreadable" => "Could not be read",
                "reset" => "Replaced by a new game",
                "removed" => "Removed",
                "replaced" => "Replaced by an earlier copy",
                "autosave" => "An autosave",
                _ => return None,
            };
            let at = time.parse().ok().or_else(|| {
                e.metadata().ok()?.modified().ok()?.duration_since(std::time::UNIX_EPOCH).ok().map(|d| d.as_secs())
            })?;
            Some(Copy { path: e.path(), why, at })
        })
        .collect();
    copies.sort_by(|a, b| b.at.cmp(&a.at).then(b.path.cmp(&a.path)));
    copies
}

/// A name for a new earlier copy of `file` that no file has yet.
fn copy_name(file: &Path, kind: &str) -> PathBuf {
    let mut t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
    loop {
        let p = file.with_extension(format!("{kind}-{t}.bak"));
        if !p.exists() {
            return p;
        }
        t += 1;
    }
}

/// The file's autosave belongs to the game in it: when that game goes to the copies, so does its autosave.
fn autosave_aside(file: &Path) -> Result<(), String> {
    let autosave = super::persistence::recovery_path(file);
    if autosave.exists() {
        std::fs::rename(&autosave, copy_name(file, "autosave")).map_err(|e| e.to_string())?;
    }
    Ok(())
}

/// REMOVE: the file becomes empty; its game (and autosave) become earlier copies.
pub(super) fn remove(file: &Path) -> Result<(), String> {
    autosave_aside(file)?;
    if file.exists() {
        std::fs::rename(file, copy_name(file, "removed")).map_err(|e| e.to_string())?;
    }
    Ok(())
}

/// PUT BACK: the copy becomes the file in use; the game in use (if any) becomes a copy.
pub(super) fn put_back(file: &Path, copy: &Path) -> Result<(), String> {
    if !copy.exists() {
        return Err("That copy is no longer there.".into());
    }
    autosave_aside(file)?;
    if file.exists() {
        std::fs::rename(file, copy_name(file, "replaced")).map_err(|e| e.to_string())?;
    }
    std::fs::rename(copy, file).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::super::persistence::{Session, recovery_path};
    use super::*;
    use firered_native_prototype::{Cell, Game};

    fn world() -> World {
        World::load(Path::new("data/world.json")).unwrap()
    }
    fn folder(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("fr3d-files-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }
    /// A game saved in FILE `n` facing `facing`.
    fn play(base: &Path, n: usize, facing: Cell, world: &World) {
        let mut game = Game::new(world, "pallet");
        let mut session = Session::open_with_seed(path(base, n), true, &mut game, world, n as u32);
        game.facing = facing;
        session.save_now(&game).unwrap();
    }
    fn facing(base: &Path, n: usize, world: &World) -> Cell {
        let mut game = Game::new(world, "pallet");
        let s = Session::open(path(base, n), true, &mut game, world);
        assert!(s.error.is_empty(), "{}", s.error);
        game.facing
    }

    /// Design section 6, test 2: a 0.5.0 save folder is FILE 1, byte for byte, until SAVE is used.
    #[test]
    fn a_0_5_0_save_is_file_1_unchanged() {
        let world = world();
        let base = folder("old");
        let fixture = Path::new("tests/fixtures/v0.2.0-save-a.json");
        std::fs::copy(fixture, path(&base, 1)).unwrap();
        let before = std::fs::read(path(&base, 1)).unwrap();
        assert!(matches!(card(&base, 1, &world), Card::Game(_)));
        assert_eq!(card(&base, 2, &world), Card::Empty);
        assert_eq!(last_played(&base, &world), Some(1), "no line: the newest file");
        let mut game = Game::new(&world, "pallet");
        let _ = Session::open(path(&base, 1), true, &mut game, &world);
        assert_eq!(std::fs::read(path(&base, 1)).unwrap(), before, "opened, not written");
        let _ = std::fs::remove_dir_all(&base);
    }

    /// Three games saved and continued in turn never touch each other's files; the last-played line.
    #[test]
    fn three_files_keep_to_themselves() {
        let world = world();
        let base = folder("three");
        assert_eq!(last_played(&base, &world), None, "no file at all");
        let faces = [Cell(1, 0), Cell(-1, 0), Cell(0, -1)];
        for n in 1..=FILES {
            play(&base, n, faces[n - 1], &world);
            set_last_played(&base, n).unwrap();
        }
        let bytes: Vec<Vec<u8>> = (1..=FILES).map(|n| std::fs::read(path(&base, n)).unwrap()).collect();
        for n in 1..=FILES {
            assert_eq!(facing(&base, n, &world), faces[n - 1], "FILE {n}");
        }
        // Saving FILE 2 again changes FILE 2 only.
        play(&base, 2, Cell(0, 1), &world);
        assert_eq!(std::fs::read(path(&base, 1)).unwrap(), bytes[0]);
        assert_eq!(std::fs::read(path(&base, 3)).unwrap(), bytes[2]);
        assert_eq!(facing(&base, 2, &world), Cell(0, 1));
        assert_eq!(last_played(&base, &world), Some(3));
        // The line naming an empty file, or missing: the newest file.
        remove(&path(&base, 3)).unwrap();
        assert_eq!(last_played(&base, &world), Some(2), "names an empty file");
        std::fs::remove_file(base.join(LAST)).unwrap();
        assert_eq!(last_played(&base, &world), Some(2), "missing");
        let _ = std::fs::remove_dir_all(&base);
    }

    /// NEW GAME on a used file keeps the old game as an earlier copy; PUT BACK restores it byte for byte;
    /// REMOVE empties the file and keeps its game and autosave.
    #[test]
    fn nothing_is_ever_deleted() {
        let world = world();
        let base = folder("copies");
        let file = path(&base, 2);
        play(&base, 2, Cell(1, 0), &world);
        let old = std::fs::read(&file).unwrap();
        // NEW GAME on FILE 2.
        let mut game = Game::new(&world, "pallet");
        let mut session = Session::open(file.clone(), true, &mut game, &world);
        session.reset(&mut game, true).unwrap();
        let copies = earlier_copies(&file);
        assert_eq!(copies.len(), 1, "{copies:?}");
        assert_eq!(copies[0].why, "Replaced by a new game");
        assert_eq!(std::fs::read(&copies[0].path).unwrap(), old);
        assert!(earlier_copies(&path(&base, 1)).is_empty(), "FILE 1 has none");
        // PUT BACK: the old game is back byte for byte; the new one is a copy.
        let new = std::fs::read(&file).unwrap();
        put_back(&file, &copies[0].path).unwrap();
        assert_eq!(std::fs::read(&file).unwrap(), old);
        let copies = earlier_copies(&file);
        assert_eq!(copies.len(), 1);
        assert_eq!(copies[0].why, "Replaced by an earlier copy");
        assert_eq!(std::fs::read(&copies[0].path).unwrap(), new);
        // REMOVE with an autosave: both become copies; the file is empty.
        std::fs::write(recovery_path(&file), b"an autosave").unwrap();
        remove(&file).unwrap();
        assert_eq!(card(&base, 2, &world), Card::Empty);
        assert!(!recovery_path(&file).exists());
        let whys: Vec<&str> = earlier_copies(&file).iter().map(|c| c.why).collect();
        assert_eq!(whys.len(), 3, "{whys:?}");
        assert!(whys.contains(&"Removed") && whys.contains(&"An autosave"), "{whys:?}");
        let _ = std::fs::remove_dir_all(&base);
    }

    /// Design section 6, test 3: an unreadable file and a newer version's file say so on their cards.
    #[test]
    fn unreadable_and_newer_files_say_so() {
        let world = world();
        let base = folder("cards");
        std::fs::write(path(&base, 1), b"not a save").unwrap();
        std::fs::write(path(&base, 3), br#"{"save_format": 99}"#).unwrap();
        assert_eq!(card(&base, 1, &world), Card::Unreadable);
        assert_eq!(card(&base, 3, &world), Card::Newer);
        let _ = std::fs::remove_dir_all(&base);
    }
}

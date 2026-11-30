//! The saves the launcher shows (BL-3014 T1, design LAUNCHER-title-and-files.md version 2, D-128): three
//! MANUAL SAVES and one AUTOSAVE. No screen yet: the launcher (T2) is built on these.
//!
//! - SAVE 1 is today's save under today's name (`native-state.json`), SAVE 2 and SAVE 3 the same name with
//!   their number. The AUTOSAVE is today's autosave file (`native-state.recovery.json`), one for all three:
//!   a 0.6.0 folder is SAVE 1 and the AUTOSAVE with no step that could fail.
//! - CONTINUE loads the newest of the four, whichever kind (H-4).
//! - The game never deletes a save. REMOVE and PUT BACK move files to the SAVE RECYCLE BIN (`<save>.<kind>-<time>.bak`;
//!   the autosave's are `native-state.autosave-<time>.bak`), as a new game and an unreadable save already did.
// The picker's parts are used by the launcher (T2); until then only by their tests.
#![allow(dead_code)]
use firered_native_prototype::World;
use std::path::{Path, PathBuf};

/// How many manual saves there are (H-3).
pub(super) const MANUAL: usize = 3;

/// One of the four saves.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Slot {
    Autosave,
    /// SAVE 1 to SAVE 3.
    Manual(usize),
}

impl Slot {
    /// The picker's order: the AUTOSAVE card, then the manual saves (H-5).
    pub const ALL: [Slot; 4] = [Slot::Autosave, Slot::Manual(1), Slot::Manual(2), Slot::Manual(3)];
    pub fn name(self) -> String {
        match self {
            Slot::Autosave => "AUTOSAVE".into(),
            Slot::Manual(n) => format!("SAVE {n}"),
        }
    }
}

/// Where a save is, in the folder `base`.
pub(super) fn path(base: &Path, slot: Slot) -> PathBuf {
    match slot {
        Slot::Autosave => base.join("native-state.recovery.json"),
        Slot::Manual(1) => base.join("native-state.json"),
        Slot::Manual(n) => base.join(format!("native-state-{n}.json")),
    }
}

/// The manual save a file is, by its name (SAVE 1 to 3), or None.
pub(super) fn manual_of(file: &Path) -> Option<usize> {
    let name = file.file_name()?.to_str()?;
    (1..=MANUAL).find(|n| path(Path::new(""), Slot::Manual(*n)).to_str() == Some(name))
}

fn stem(file: &Path) -> String {
    file.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default()
}

/// What a save's card shows (design section 3, LOAD GAME).
#[derive(Clone, Debug, PartialEq)]
pub(super) enum Card {
    Empty,
    /// "This save can't be read."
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

/// The card of one save. Reading a save never changes it.
pub(super) fn card(base: &Path, slot: Slot, world: &World) -> Card {
    let file = path(base, slot);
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

/// CONTINUE's save: the newest of the four that holds a game (by its save time; within one second, the
/// file written last), or none.
pub(super) fn newest(base: &Path, world: &World) -> Option<Slot> {
    Slot::ALL
        .into_iter()
        .filter_map(|slot| match card(base, slot, world) {
            Card::Game(s) => Some((slot, s.saved_at)),
            _ => None,
        })
        .max_by_key(|(slot, at)| (*at, std::fs::metadata(path(base, *slot)).and_then(|m| m.modified()).ok()))
        .map(|(slot, _)| slot)
}

/// One of a save's copies in the SAVE RECYCLE BIN.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Copy {
    pub path: PathBuf,
    /// What made it, in the list's words.
    pub why: &'static str,
    /// Seconds since 1970 (from its name, else its file time).
    pub at: u64,
}

/// A save's copies in the SAVE RECYCLE BIN, newest first. The copy kept on every save (`<save>.bak`) is not one: it is
/// replaced each time. The autosave's copies are its own; SAVE 1's are the rest of `native-state.*.bak`.
pub(super) fn earlier_copies(base: &Path, slot: Slot) -> Vec<Copy> {
    let prefix = match slot {
        Slot::Autosave => "native-state.".to_string(),
        Slot::Manual(_) => format!("{}.", stem(&path(base, slot))),
    };
    let Ok(entries) = std::fs::read_dir(base) else { return Vec::new() };
    let mut copies: Vec<Copy> = entries
        .flatten()
        .filter_map(|e| {
            let name = e.file_name().to_string_lossy().into_owned();
            let middle = name.strip_prefix(&prefix)?.strip_suffix(".bak")?;
            let (kind, time) = middle.rsplit_once('-').unwrap_or((middle, ""));
            // The autosave's copies belong to the AUTOSAVE card, every other kind to its manual save.
            if (kind == "autosave") != (slot == Slot::Autosave) {
                return None;
            }
            let why = match kind {
                "format1" => "Kept before an update",
                "unreadable" => "Could not be read",
                "reset" => "Replaced by a new game",
                "removed" => "Removed",
                "replaced" => "Replaced by PUT BACK",
                "overwritten" => "Replaced by another game",
                "autosave" => "An earlier autosave",
                _ => return None,
            };
            let at = time.parse().ok().or_else(|| e.metadata().ok()?.modified().ok()?.duration_since(std::time::UNIX_EPOCH).ok().map(|d| d.as_secs()))?;
            Some(Copy { path: e.path(), why, at })
        })
        .collect();
    copies.sort_by(|a, b| b.at.cmp(&a.at).then(b.path.cmp(&a.path)));
    copies
}

/// A name for a new copy of a save in the SAVE RECYCLE BIN that no file has yet.
fn copy_name(base: &Path, slot: Slot, kind: &str) -> PathBuf {
    let mut t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
    let (owner, kind) = match slot {
        Slot::Autosave => (path(base, Slot::Manual(1)), "autosave"),
        Slot::Manual(_) => (path(base, slot), kind),
    };
    loop {
        let p = owner.with_extension(format!("{kind}-{t}.bak"));
        if !p.exists() {
            return p;
        }
        t += 1;
    }
}

/// REMOVE: the save becomes empty; what it held goes to the SAVE RECYCLE BIN.
pub(super) fn remove(base: &Path, slot: Slot) -> Result<(), String> {
    let file = path(base, slot);
    if file.exists() {
        std::fs::rename(&file, copy_name(base, slot, "removed")).map_err(|e| e.to_string())?;
    }
    Ok(())
}

/// Deletes one copy in the SAVE RECYCLE BIN for good (H-18): the only place the game deletes a save file. Refuses anything
/// that is not a copy in the SAVE RECYCLE BIN (`native-state*.<kind>-<time>.bak`).
pub(super) fn delete_copy(copy: &Path) -> Result<(), String> {
    let name = copy.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let is_copy = name.starts_with("native-state") && name.ends_with(".bak") && name.matches('.').count() >= 2;
    if !is_copy {
        return Err("Only a save in the SAVE RECYCLE BIN can be deleted for good.".into());
    }
    std::fs::remove_file(copy).map_err(|e| e.to_string())
}

/// PUT BACK: the copy becomes the save; what the save held (if anything) becomes a copy.
pub(super) fn put_back(base: &Path, slot: Slot, copy: &Path) -> Result<(), String> {
    if !copy.exists() {
        return Err("That copy is no longer there.".into());
    }
    let file = path(base, slot);
    if file.exists() {
        std::fs::rename(&file, copy_name(base, slot, "replaced")).map_err(|e| e.to_string())?;
    }
    std::fs::rename(copy, file).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::super::persistence::Session;
    use super::*;
    use firered_native_prototype::{Cell, Game};

    fn world() -> World {
        World::load(Path::new("data/world.json")).unwrap()
    }
    fn folder(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("fr3d-saves-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }
    /// A game saved in SAVE `n` facing `facing`.
    fn play(base: &Path, n: usize, facing: Cell, world: &World) {
        let mut game = Game::new(world, "pallet");
        let mut session = Session::open_with_seed(path(base, Slot::Manual(n)), true, &mut game, world, n as u32);
        game.facing = facing;
        session.save_now(&game).unwrap();
    }
    fn facing(base: &Path, n: usize, world: &World) -> Cell {
        let mut game = Game::new(world, "pallet");
        let s = Session::open(path(base, Slot::Manual(n)), true, &mut game, world);
        assert!(s.error.is_empty(), "{}", s.error);
        game.facing
    }

    /// Design section 7, test 2: a 0.6.0 folder is SAVE 1 and the AUTOSAVE, byte for byte.
    #[test]
    fn a_0_6_0_folder_is_save_1_and_the_autosave_unchanged() {
        let world = world();
        let base = folder("old");
        let fixture = Path::new("tests/fixtures/v0.2.0-save-a.json");
        std::fs::copy(fixture, path(&base, Slot::Manual(1))).unwrap();
        std::fs::copy(fixture, path(&base, Slot::Autosave)).unwrap();
        let before = std::fs::read(path(&base, Slot::Manual(1))).unwrap();
        assert!(matches!(card(&base, Slot::Manual(1), &world), Card::Game(_)));
        assert!(matches!(card(&base, Slot::Autosave, &world), Card::Game(_)));
        assert_eq!(card(&base, Slot::Manual(2), &world), Card::Empty);
        let mut game = Game::new(&world, "pallet");
        let _ = Session::open(path(&base, Slot::Manual(1)), true, &mut game, &world);
        assert_eq!(std::fs::read(path(&base, Slot::Manual(1))).unwrap(), before, "opened, not written");
        assert_eq!(manual_of(&path(&base, Slot::Manual(3))), Some(3));
        assert_eq!(manual_of(&path(&base, Slot::Autosave)), None);
        let _ = std::fs::remove_dir_all(&base);
    }

    /// Three games saved in turn never touch each other's saves; CONTINUE is the newest, in any order.
    #[test]
    fn three_manual_saves_keep_to_themselves_and_continue_is_the_newest() {
        let world = world();
        let base = folder("three");
        assert_eq!(newest(&base, &world), None, "no save at all");
        let faces = [Cell(1, 0), Cell(-1, 0), Cell(0, -1)];
        for n in [2, 3, 1] {
            play(&base, n, faces[n - 1], &world);
            assert_eq!(newest(&base, &world), Some(Slot::Manual(n)), "after SAVE {n}");
        }
        let bytes: Vec<Vec<u8>> = (1..=MANUAL).map(|n| std::fs::read(path(&base, Slot::Manual(n))).unwrap()).collect();
        for n in 1..=MANUAL {
            assert_eq!(facing(&base, n, &world), faces[n - 1], "SAVE {n}");
        }
        play(&base, 2, Cell(0, 1), &world);
        assert_eq!(std::fs::read(path(&base, Slot::Manual(1))).unwrap(), bytes[0]);
        assert_eq!(std::fs::read(path(&base, Slot::Manual(3))).unwrap(), bytes[2]);
        assert_eq!(newest(&base, &world), Some(Slot::Manual(2)));
        // An autosave written a second later: CONTINUE is the autosave.
        std::thread::sleep(std::time::Duration::from_millis(1100));
        let mut game = Game::new(&world, "pallet");
        let mut session = Session::open(path(&base, Slot::Manual(3)), true, &mut game, &world);
        session.autosave = true;
        session.save_recovery(&game).unwrap();
        assert_eq!(newest(&base, &world), Some(Slot::Autosave));
        let _ = std::fs::remove_dir_all(&base);
    }

    /// Nothing is deleted: REMOVE keeps the save as a copy, PUT BACK restores it byte for byte, and the
    /// autosave's copies are its own.
    #[test]
    fn nothing_is_ever_deleted() {
        let world = world();
        let base = folder("copies");
        play(&base, 2, Cell(1, 0), &world);
        let old = std::fs::read(path(&base, Slot::Manual(2))).unwrap();
        remove(&base, Slot::Manual(2)).unwrap();
        assert_eq!(card(&base, Slot::Manual(2), &world), Card::Empty);
        let copies = earlier_copies(&base, Slot::Manual(2));
        assert_eq!(copies.len(), 1, "{copies:?}");
        assert_eq!(copies[0].why, "Removed");
        assert!(earlier_copies(&base, Slot::Manual(1)).is_empty());
        // A new game in SAVE 2, then PUT BACK: the old game is back byte for byte; the new one is a copy.
        play(&base, 2, Cell(0, 1), &world);
        let new = std::fs::read(path(&base, Slot::Manual(2))).unwrap();
        put_back(&base, Slot::Manual(2), &copies[0].path).unwrap();
        assert_eq!(std::fs::read(path(&base, Slot::Manual(2))).unwrap(), old);
        let copies = earlier_copies(&base, Slot::Manual(2));
        assert_eq!(copies.len(), 1);
        assert_eq!(copies[0].why, "Replaced by PUT BACK");
        assert_eq!(std::fs::read(&copies[0].path).unwrap(), new);
        // The autosave: removed, it is a copy of the AUTOSAVE card, not of SAVE 1.
        std::fs::write(path(&base, Slot::Autosave), b"an autosave").unwrap();
        remove(&base, Slot::Autosave).unwrap();
        assert_eq!(card(&base, Slot::Autosave, &world), Card::Empty);
        let autos = earlier_copies(&base, Slot::Autosave);
        assert_eq!(autos.len(), 1);
        assert_eq!(autos[0].why, "An earlier autosave");
        assert!(earlier_copies(&base, Slot::Manual(1)).is_empty());
        // H-18: a copy deleted for good is gone; nothing but a copy can be deleted that way.
        delete_copy(&autos[0].path).unwrap();
        assert!(!autos[0].path.exists() && earlier_copies(&base, Slot::Autosave).is_empty());
        assert!(delete_copy(&path(&base, Slot::Manual(2))).is_err(), "a save itself is never deleted");
        assert!(path(&base, Slot::Manual(2)).exists());
        let _ = std::fs::remove_dir_all(&base);
    }

    /// Design section 7, test 4: an unreadable save and a newer version's save say so on their cards.
    #[test]
    fn unreadable_and_newer_saves_say_so() {
        let world = world();
        let base = folder("cards");
        std::fs::write(path(&base, Slot::Manual(1)), b"not a save").unwrap();
        std::fs::write(path(&base, Slot::Manual(3)), br#"{"save_format": 99}"#).unwrap();
        assert_eq!(card(&base, Slot::Manual(1), &world), Card::Unreadable);
        assert_eq!(card(&base, Slot::Manual(3), &world), Card::Newer);
        assert_eq!(newest(&base, &world), None);
        let _ = std::fs::remove_dir_all(&base);
    }
}

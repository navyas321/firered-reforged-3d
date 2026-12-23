//! The saves the launcher shows (BL-3014 T1, design LAUNCHER-title-and-files.md version 2, D-128): three
//! MANUAL SAVES and one AUTOSAVE. No screen yet: the launcher (T2) is built on these.
//!
//! - SAVE 1 is today's save under today's name (`native-state.json`), SAVE 2 and SAVE 3 the same name with
//!   their number. The AUTOSAVE is today's autosave file (`native-state.recovery.json`), one for all three:
//!   a 0.6.0 folder is SAVE 1 and the AUTOSAVE with no step that could fail.
//! - CONTINUE loads the newest of the four, whichever kind (H-4).
//! - Version 3 (section 11, D-281): DELETE deletes a save for good, with everything the game kept of it. Each of
//!   SAVE 1 to SAVE 3 keeps one previous file (`<save>.bak`) as the unseen guard against a failed write (V3-5);
//!   the AUTOSAVE keeps none (V3-13). The folder `old saves` is deleted at start.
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
    /// V3-5: the save could not be read and its one previous file was: "This save was damaged. The last good
    /// one was loaded." The summary is the previous file's.
    Damaged(Summary),
    /// "This save can't be read."
    Unreadable,
    /// "Made by a newer version of the game."
    Newer,
    /// A save of the new world, met on the old maps: it is good, and waits for Setup.
    NeedsNewMaps,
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
    /// The game's own trainer ID, drawn at its start: which game a save holds (V3-3, V3-4).
    pub trainer_id: u32,
    /// The player's name the save holds (Y-6; RED for one made before names).
    pub player: String,
    /// The player of the save is the girl: the title draws her.
    pub girl: bool,
}

/// The card of one save. Reading a save never changes it.
pub(super) fn card(base: &Path, slot: Slot, world: &World) -> Card {
    let file = path(base, slot);
    let _ = super::persistence::finish_writing(&file);
    let Ok(bytes) = std::fs::read(&file) else { return Card::Empty };
    let format = serde_json::from_slice::<serde_json::Value>(&bytes).ok().and_then(|v| v.get("save_format").and_then(|f| f.as_u64()));
    if format.is_some_and(|f| f > u64::from(super::persistence::NEW_WORLD_FORMAT)) {
        return Card::Newer;
    }
    if super::persistence::needs_new_maps(&bytes, world) {
        return Card::NeedsNewMaps;
    }
    let data = firered_native_prototype::core::Data::source();
    match super::persistence::read_summary(&file, &data, world) {
        Ok(s) => Card::Game(s),
        Err(_) => match previous(base, slot).map(|p| super::persistence::read_summary(&p, &data, world)) {
            Some(Ok(s)) => Card::Damaged(s),
            _ => Card::Unreadable,
        },
    }
}

/// CONTINUE's save: the newest of the four that holds a game (by its save time; within one second, the
/// file written last), or none.
pub(super) fn newest(base: &Path, world: &World) -> Option<Slot> {
    Slot::ALL
        .into_iter()
        .filter_map(|slot| match card(base, slot, world) {
            Card::Game(s) | Card::Damaged(s) => Some((slot, s.saved_at)),
            _ => None,
        })
        .max_by_key(|(slot, at)| (*at, std::fs::metadata(path(base, *slot)).and_then(|m| m.modified()).ok()))
        .map(|(slot, _)| slot)
}

/// The one previous file of SAVE 1 to SAVE 3 (V3-5), kept until the next save succeeds; the AUTOSAVE has none
/// (V3-13).
pub(super) fn previous(base: &Path, slot: Slot) -> Option<PathBuf> {
    match slot {
        Slot::Autosave => None,
        Slot::Manual(_) => Some(path(base, slot).with_extension("bak")),
    }
}

/// DELETE (V3-2): the save and everything the game kept of it (its previous file, a write left half way) are
/// removed from the disk for good.
pub(super) fn delete(base: &Path, slot: Slot) -> Result<(), String> {
    let file = path(base, slot);
    for f in [Some(file.clone()), previous(base, slot), Some(file.with_extension("pending"))].into_iter().flatten() {
        match std::fs::remove_file(&f) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => {
                return Err(format!("{} could not be deleted: {e}", slot.name()));
            }
            _ => {}
        }
    }
    Ok(())
}

/// The folder the copies older versions kept were moved into (V3-6); the game deletes it at start.
pub(super) const OLD_SAVES: &str = "old saves";

/// Whether a file in the saves' folder is a copy an older version kept (removed, overwritten, put back, reset,
/// unreadable, autosave and update copies, all `native-state*.bak`). Not one: a save's own previous file (V3-5).
fn is_old_copy(name: &str) -> bool {
    let guard = (1..=MANUAL).any(|n| path(Path::new(""), Slot::Manual(n)).with_extension("bak").to_str() == Some(name));
    name.starts_with("native-state") && name.ends_with(".bak") && !guard
}

/// Owner's decision 2026-12-04 (review row 51, A-131/A-132 changed): the game deletes the old recycle bin's copies itself:
/// the folder `old saves` and the loose old copies beside the saves (what a player updating from before V3-6 still has).
/// The saves and each save's previous file (the guard against a failed write, V3-5) are never touched. Returns how many
/// things it deleted (0 when there were none, so a later start does nothing and says nothing).
pub(super) fn delete_old_saves(base: &Path) -> Result<usize, String> {
    let mut deleted = 0;
    if let Ok(entries) = std::fs::read_dir(base) {
        let loose: Vec<PathBuf> = entries
            .flatten()
            .filter(|e| e.file_type().is_ok_and(|t| t.is_file()) && is_old_copy(&e.file_name().to_string_lossy()))
            .map(|e| e.path())
            .collect();
        for f in loose {
            std::fs::remove_file(&f).map_err(|e| format!("could not delete {}: {e}", f.display()))?;
            deleted += 1;
        }
    }
    let folder = base.join(OLD_SAVES);
    if folder.is_dir() {
        let held = std::fs::read_dir(&folder).map(|d| d.count()).unwrap_or(0);
        std::fs::remove_dir_all(&folder).map_err(|e| format!("could not delete the folder '{OLD_SAVES}': {e}"))?;
        deleted += held.max(1);
    }
    Ok(deleted)
}

/// V3-4: the AUTOSAVE's game when no SAVE holds that game (by its trainer ID), so a new game's first autosave
/// would be its last trace; None otherwise.
pub(super) fn autosave_only(base: &Path, world: &World) -> Option<Summary> {
    let Card::Game(auto) = card(base, Slot::Autosave, world) else { return None };
    let held = (1..=MANUAL).any(|n| match card(base, Slot::Manual(n), world) {
        Card::Game(s) | Card::Damaged(s) => s.trainer_id == auto.trainer_id,
        _ => false,
    });
    (!held).then_some(auto)
}

/// A game's facts in a question: "(RED, ROUTE 4, 1:12)" (V3-3, V3-4), with the save's player name.
pub(super) fn facts(s: &Summary) -> String {
    format!("({}, {}, {}:{:02})", s.player, s.place.to_uppercase(), s.play_seconds / 3600, s.play_seconds / 60 % 60)
}

#[cfg(test)]
mod tests {
    use super::super::persistence::Session;
    use super::*;
    use firered_native_prototype::{Cell, Game};

    fn world() -> World {
        World::load(&firered_native_prototype::game_data("world.json")).unwrap()
    }
    fn folder(name: &str) -> firered_native_prototype::TestPath {
        let dir = firered_native_prototype::TestPath::new(format!("fr3d-saves-{name}-{}", firered_native_prototype::test_run_id()));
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
        let fixture = &std::path::Path::new(firered_native_prototype::PROJECT_ROOT).join("tests/fixtures/v0.2.0-save-a.json");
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

    /// V3 test 1: DELETE leaves no file of that save (nor its previous file or a half write) and touches no other
    /// save; the AUTOSAVE is deleted the same way.
    #[test]
    fn delete_removes_a_save_for_good() {
        let world = world();
        let base = folder("delete");
        play(&base, 2, Cell(1, 0), &world);
        play(&base, 2, Cell(0, 1), &world);
        play(&base, 3, Cell(1, 0), &world);
        assert!(previous(&base, Slot::Manual(2)).unwrap().exists(), "the second save's previous file");
        std::fs::write(path(&base, Slot::Manual(2)).with_extension("pending"), b"half").unwrap();
        let three = std::fs::read(path(&base, Slot::Manual(3))).unwrap();
        delete(&base, Slot::Manual(2)).unwrap();
        assert_eq!(card(&base, Slot::Manual(2), &world), Card::Empty);
        let left: Vec<String> = std::fs::read_dir(&base).unwrap().flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect();
        assert!(!left.iter().any(|n| n.starts_with("native-state-2")), "{left:?}");
        assert_eq!(std::fs::read(path(&base, Slot::Manual(3))).unwrap(), three);
        std::fs::write(path(&base, Slot::Autosave), b"an autosave").unwrap();
        delete(&base, Slot::Autosave).unwrap();
        assert!(!path(&base, Slot::Autosave).exists());
        delete(&base, Slot::Manual(1)).unwrap();
        let _ = std::fs::remove_dir_all(&base);
    }

    /// Review row 51: the folder `old saves` and the loose old copies are deleted at start, once; the saves, their previous
    /// files and every other file beside them stay.
    #[test]
    fn old_saves_folder_is_deleted_once() {
        let world = world();
        let base = folder("old-saves");
        play(&base, 1, Cell(1, 0), &world);
        play(&base, 1, Cell(0, 1), &world);
        let old = base.join(OLD_SAVES);
        std::fs::create_dir_all(old.join("inner")).unwrap();
        std::fs::write(old.join("native-state.removed-1700000000.bak"), b"copy 0").unwrap();
        std::fs::write(old.join("inner").join("x.bak"), b"copy 1").unwrap();
        std::fs::write(base.join("native-integration-1.json"), b"not ours").unwrap();
        // Loose copies of a player who updates from before V3-6.
        let loose = ["native-state.removed-1700000000.bak", "native-state-2.overwritten-1700000001.bak", "native-state.format1.bak"];
        for n in loose {
            std::fs::write(base.join(n), b"loose").unwrap();
        }
        let save = std::fs::read(path(&base, Slot::Manual(1))).unwrap();
        let prev = std::fs::read(previous(&base, Slot::Manual(1)).unwrap()).unwrap();
        assert_eq!(delete_old_saves(&base).unwrap(), 2 + loose.len());
        assert!(!old.exists(), "the folder is gone");
        assert!(loose.iter().all(|n| !base.join(n).exists()), "the loose old copies are gone");
        assert_eq!(std::fs::read(path(&base, Slot::Manual(1))).unwrap(), save);
        assert_eq!(std::fs::read(previous(&base, Slot::Manual(1)).unwrap()).unwrap(), prev, "the guard stays");
        assert!(base.join("native-integration-1.json").exists());
        assert_eq!(delete_old_saves(&base).unwrap(), 0, "the second start deletes nothing");
        // A folder that is not there is not an error (a fresh install).
        assert_eq!(delete_old_saves(&base.join("nowhere")).unwrap(), 0);
        let _ = std::fs::remove_dir_all(&base);
    }

    /// The Workhorse's review: the copy 0.7.3 kept on every save is `native-state-2.json` -> `native-state-2.bak`
    /// (its persistence.rs:461, path.with_extension("bak")), which is this version's previous file. After an
    /// update it stays beside the save (only the other old copies go) and a damaged save loads from it at once.
    #[test]
    fn the_copy_0_7_3_kept_is_the_previous_file_after_an_update() {
        let world = world();
        let base = folder("from-0-7-3");
        play(&base, 2, Cell(1, 0), &world);
        let good = std::fs::read(path(&base, Slot::Manual(2))).unwrap();
        // As 0.7.3 left the folder: its copy under its own name, an old bin copy, and the save damaged since.
        std::fs::write(base.join("native-state-2.bak"), &good).unwrap();
        std::fs::write(base.join("native-state-2.overwritten-1700000000.bak"), b"old").unwrap();
        std::fs::write(path(&base, Slot::Manual(2)), b"{ damaged").unwrap();
        assert_eq!(previous(&base, Slot::Manual(2)), Some(base.join("native-state-2.bak")));
        assert_eq!(delete_old_saves(&base).unwrap(), 1, "only the bin copy goes");
        assert_eq!(std::fs::read(base.join("native-state-2.bak")).unwrap(), good, "0.7.3's copy stays, untouched");
        assert!(matches!(card(&base, Slot::Manual(2), &world), Card::Damaged(_)), "and the damaged save loads from it");
        let _ = std::fs::remove_dir_all(&base);
    }

    /// V3-4: the AUTOSAVE's game counts as held when a SAVE holds the same game (its trainer ID), else it is the
    /// game's only trace; the facts read "(RED, PLACE, h:mm)".
    #[test]
    fn an_autosave_no_save_holds_is_found() {
        let world = world();
        let base = folder("autosave-only");
        assert_eq!(autosave_only(&base, &world), None, "no autosave");
        let mut game = Game::new(&world, "pallet");
        let mut session = Session::open_with_seed(path(&base, Slot::Manual(1)), true, &mut game, &world, 9);
        session.autosave = true;
        session.state.play_seconds = 72 * 60;
        session.save_recovery(&game).unwrap();
        let only = autosave_only(&base, &world).expect("no SAVE holds it");
        assert_eq!(facts(&only), "(RED, PALLET TOWN, 1:12)");
        session.save_now(&game).unwrap();
        assert_eq!(autosave_only(&base, &world), None, "SAVE 1 holds the same game");
        let mut other = Game::new(&world, "pallet");
        let mut new_game = Session::new_game(path(&base, Slot::Manual(1)), &mut other, &world);
        new_game.save_now(&other).unwrap();
        assert!(autosave_only(&base, &world).is_some(), "SAVE 1 now holds another game");
        let _ = std::fs::remove_dir_all(&base);
    }

    /// V3 test 5 (V3-1): no text the game or Setup shows names the old bin (the string literals of their sources),
    /// but V3-6's one line, which has to name what is gone. The team screen's "PUT BACK" (a picked Pokemon put
    /// back, nothing of saves) is its own word.
    #[test]
    fn no_text_names_the_recycle_bin() {
        let lit = regex_lite_strings;
        let mut hits = Vec::new();
        for dir in [std::path::Path::new(firered_native_prototype::PROJECT_ROOT).join("src"), std::path::Path::new(firered_native_prototype::PROJECT_ROOT).join("app-base/src"), std::path::Path::new(firered_native_prototype::REPO_ROOT).join("installer/src")] {
            for entry in std::fs::read_dir(dir).unwrap().flatten() {
                let p = entry.path();
                if p.extension().and_then(|e| e.to_str()) != Some("rs") {
                    continue;
                }
                let name = p.file_name().unwrap().to_string_lossy().into_owned();
                let body = std::fs::read_to_string(&p).unwrap();
                for (n, line) in body.lines().enumerate() {
                    for s in lit(line) {
                        let upper = s.to_uppercase();
                        let bin = upper.contains("RECYCLE BIN") || upper.contains("EARLIER COPIES") || upper.contains("PUT BACK");
                        // Allowed (section 11, test 5): V3-6's line, which has to name what is gone; the team and
                        // Boxes screens' own "put back", which is about a Pokemon, not about saves (planning
                        // session, 2026-11-30); and this test's own words.
                        let allowed = (name == "pokemon_screen.rs" && s == "PUT BACK")
                            || (name == "bag_draw.rs" && s == "PUT BACK")
                            || (name == "controller_routes.rs" && s == "back; put back")
                            || (name == "files.rs" && (line.contains("upper.contains") || line.contains("_screen.rs") || line.contains("bag_draw.rs") || line.contains("controller_routes.rs")));
                        if bin && !allowed {
                            hits.push(format!("{name}:{}: {s}", n + 1));
                        }
                    }
                }
            }
        }
        assert!(hits.is_empty(), "{hits:#?}");
    }

    /// The string literals on one line of Rust (escapes kept as written; enough for a text search).
    fn regex_lite_strings(line: &str) -> Vec<String> {
        let mut out = Vec::new();
        let mut chars = line.char_indices().peekable();
        while let Some((i, c)) = chars.next() {
            if c == '/' && line[i..].starts_with("//") {
                break;
            }
            if c != '"' {
                continue;
            }
            let mut s = String::new();
            let mut escaped = false;
            for (_, d) in chars.by_ref() {
                if escaped {
                    escaped = false;
                    s.push(d);
                } else if d == '\\' {
                    escaped = true;
                } else if d == '"' {
                    break;
                } else {
                    s.push(d);
                }
            }
            out.push(s);
        }
        out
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

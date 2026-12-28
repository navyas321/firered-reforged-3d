//! Where the player's game files were, and the update that adds from them by itself (BL-2928 step A2,
//! design SETUP-what-to-add-again.md 3.3, decision D-58).
//!
//! - After an import works or fails (not on a player's Stop), Setup remembers the location of each file it used in `setup-choices.json` in the
//!   game folder: the path and the file's fingerprint (size and SHA-1 of its first and last MiB, never its
//!   contents). For the keys file only its location (S-5). The files of a failed import are added again by the next update.
//! - During an update, a group made by an older recipe is added again as a step of the update, with no
//!   question, when every remembered file it needs is still there and unchanged. A group that is current or
//!   was made by a newer version is left alone (S-4).
//! - A file that has moved, changed or gone does not stop the update: the end of the update names it in one
//!   line with a button to choose it, in plain words.
//! - Uninstall removes the file, with or without "keep my save".
use crate::install::{Bdsp, LetsGo, Plan};
use crate::notes::{self, Source, State};
use std::path::{Path, PathBuf};

pub const FILE: &str = "setup-choices.json";

/// One remembered file: where it was and, except for the keys file, what it was.
#[derive(Clone, Debug, PartialEq)]
pub struct Remembered {
    pub path: PathBuf,
    pub source: Option<Source>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Choices {
    pub firered: Option<Remembered>,
    pub letsgo_game: Option<Remembered>,
    pub letsgo_update: Option<Remembered>,
    /// Pokémon Brilliant Diamond's game and update (its keys file is `keys`, the one Let's Go uses).
    pub bdsp_game: Option<Remembered>,
    pub bdsp_update: Option<Remembered>,
    pub keys: Option<Remembered>,
    /// The sources ("FireRed", "Let's Go", "Brilliant Diamond") whose last import failed: an update adds them though no note says they were added.
    pub unfinished: Vec<String>,
}

fn to_json(r: &Option<Remembered>) -> serde_json::Value {
    match r {
        None => serde_json::Value::Null,
        Some(r) => serde_json::json!({
            "path": r.path,
            "source": r.source.as_ref().map(|s| serde_json::json!({"name": s.name, "size": s.size, "fingerprint": s.fingerprint})),
        }),
    }
}

fn from_json(v: &serde_json::Value) -> Option<Remembered> {
    let path = PathBuf::from(v.get("path")?.as_str()?);
    let source = v.get("source").filter(|s| !s.is_null()).map(|s| Source {
        name: s["name"].as_str().unwrap_or_default().into(),
        size: s["size"].as_u64().unwrap_or(0),
        fingerprint: s["fingerprint"].as_str().unwrap_or_default().into(),
    });
    Some(Remembered { path, source })
}

/// What Setup remembers for this install (nothing when the file is missing or damaged).
pub fn read(dir: &Path) -> Choices {
    let Ok(v) = std::fs::read_to_string(dir.join(FILE)).map(|t| serde_json::from_str::<serde_json::Value>(&t).unwrap_or_default()) else {
        return Choices::default();
    };
    Choices {
        firered: from_json(&v["firered"]),
        letsgo_game: from_json(&v["letsgo_game"]),
        letsgo_update: from_json(&v["letsgo_update"]),
        bdsp_game: from_json(&v["bdsp_game"]),
        bdsp_update: from_json(&v["bdsp_update"]),
        keys: from_json(&v["keys"]),
        unfinished: v["unfinished"].as_array().into_iter().flatten().filter_map(|s| s.as_str().map(String::from)).collect(),
    }
}

fn write(dir: &Path, c: &Choices) -> std::io::Result<()> {
    let v = serde_json::json!({
        "firered": to_json(&c.firered),
        "letsgo_game": to_json(&c.letsgo_game),
        "letsgo_update": to_json(&c.letsgo_update),
        "bdsp_game": to_json(&c.bdsp_game),
        "bdsp_update": to_json(&c.bdsp_update),
        "keys": to_json(&c.keys),
        "unfinished": c.unfinished,
    });
    let tmp = dir.join(format!("{FILE}.tmp"));
    std::fs::write(&tmp, serde_json::to_string_pretty(&v).unwrap_or_default())?;
    std::fs::rename(tmp, dir.join(FILE))
}

fn remembered(path: &Path, fingerprinted: bool) -> Option<Remembered> {
    let source = if fingerprinted { Some(notes::fingerprint(path).ok()?) } else { None };
    Some(Remembered { path: path.to_path_buf(), source })
}

/// What a part's import does to the memory of its files: `remember` them when it ended well, and when it failed too (they were read as that game's, so
/// the failure may be ours: the next update tries them again). A player's Stop remembers nothing.
pub fn after_import(dir: &Path, source: &str, ended: Result<(), &str>, remember: impl FnOnce(&Path) -> std::io::Result<()>) -> std::io::Result<()> {
    if ended == Err(crate::install::CANCELLED) {
        return Ok(());
    }
    remember(dir)?;
    let mut c = read(dir);
    c.unfinished.retain(|s| s != source);
    if ended.is_err() {
        c.unfinished.push(source.into());
    }
    write(dir, &c)
}

/// Remember the FireRed file.
pub fn remember_firered(dir: &Path, rom: &Path) -> std::io::Result<()> {
    let mut c = read(dir);
    c.firered = remembered(rom, true);
    write(dir, &c)
}

/// Remember Let's Go's files: the game, its update (or that there was none) and the keys file.
pub fn remember_letsgo(dir: &Path, lg: &LetsGo) -> std::io::Result<()> {
    let mut c = read(dir);
    c.letsgo_game = remembered(&lg.game.path, true);
    c.letsgo_update = lg.update.as_ref().and_then(|u| remembered(&u.path, true));
    c.keys = remembered(&lg.keys.path, false);
    write(dir, &c)
}

/// Remember Brilliant Diamond's files: the game, its update (or that there was none) and the keys file.
pub fn remember_bdsp(dir: &Path, bd: &Bdsp) -> std::io::Result<()> {
    let mut c = read(dir);
    c.bdsp_game = remembered(&bd.game.path, true);
    c.bdsp_update = bd.update.as_ref().and_then(|u| remembered(&u.path, true));
    c.keys = remembered(&bd.keys.path, false);
    write(dir, &c)
}

/// "Forget where my game files are".
pub fn forget(dir: &Path) {
    let _ = std::fs::remove_file(dir.join(FILE));
}

pub fn any(dir: &Path) -> bool {
    dir.join(FILE).is_file()
}

/// The remembered file is where it was and, when fingerprinted, unchanged.
fn still_there(r: &Remembered, reader: &mut impl Reader) -> bool {
    r.path.is_file() && r.source.as_ref().is_none_or(|s| reader.read(&r.path, |p, come| notes::fingerprint_counted(p, come).map_err(|e| e.to_string())).is_some_and(|now| now == *s))
}

/// How a player's file is read while what an update can add again is worked out: on the calling thread (`Direct`, a run with no window), or watched, with
/// Stop (the window's job).
pub trait Reader {
    /// None: the file could not be read, or the player stopped the reading of it.
    fn read<T: Send + 'static>(&mut self, path: &Path, read: impl FnOnce(&Path, &std::sync::atomic::AtomicU64) -> Result<T, String> + Send + 'static) -> Option<T>;
}

pub struct Direct;

impl Reader for Direct {
    fn read<T: Send + 'static>(&mut self, path: &Path, read: impl FnOnce(&Path, &std::sync::atomic::AtomicU64) -> Result<T, String> + Send + 'static) -> Option<T> {
        read(path, &std::sync::atomic::AtomicU64::new(0)).ok()
    }
}

/// What an update can add again by itself, and what it can't.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Ready {
    /// The FireRed file, when a FireRed group is older and the file is unchanged.
    pub firered: Option<PathBuf>,
    /// The Let's Go game, its update and the keys file, when a Let's Go group is older and all are unchanged.
    pub letsgo: Option<(PathBuf, Option<PathBuf>, PathBuf)>,
    /// The Brilliant Diamond game, its update and the keys file, when a Brilliant Diamond group is older and all are unchanged.
    pub bdsp: Option<(PathBuf, Option<PathBuf>, PathBuf)>,
    /// One plain line per source that could be improved but whose files have moved or changed.
    pub missing: Vec<String>,
}

/// BUG-5e1a7c1c: said when the added places' Brilliant Diamond look cannot be put on and no group of its own has a line.
const UNDRESSED_LINE: &str = "The places added to Let's Go's maps keep Let's Go's look: choose your Brilliant Diamond files again to dress them.";

/// D-58: for an installed game, the sources whose groups were made by an older recipe, split into those
/// whose remembered files are all still there (added again with no question) and those that need the player.
pub fn ready(dir: &Path) -> Ready {
    ready_by(dir, &mut Direct, [false; 3])
}

/// `ready`, for a run that was given files itself: `given` says which of FireRed, Let's Go and Brilliant Diamond the player chose
/// in this run. A source chosen in this run is made again from those files, so it is neither added from the remembered ones nor
/// listed as not added.
fn ready_by(dir: &Path, reader: &mut impl Reader, given: [bool; 3]) -> Ready {
    let [given_firered, given_letsgo, given_bdsp] = given;
    let mut out = Ready::default();
    if !dir.join(crate::system::GAME_EXE).exists() {
        return out;
    }
    let states = notes::status(dir);
    let older = |from: &str| states.iter().any(|(r, s, _)| r.from == from && matches!(s, State::CanBeImproved(_) | State::Damaged));
    let c = read(dir);
    let due = |from: &str| older(from) || c.unfinished.iter().any(|s| s == from);
    if due("FireRed") && !given_firered {
        match &c.firered {
            Some(r) if still_there(r, reader) => out.firered = Some(r.path.clone()),
            _ => out.missing.extend(notes::stale_line(&states, "FireRed")),
        }
    }
    // BUG-5e1a7c1c: the made world's added places wear Brilliant Diamond's look, so whatever makes the world is handed its files, though no
    // group of its own is due; and a whole world left without it (no `dressed` mark) is made again from both games to put it on.
    let world = dir.join("assets/letsgo/world");
    let had_bd = c.bdsp_game.is_some();
    let undressed = had_bd && world.join("whole").is_file() && !world.join("dressed").is_file();
    let dresses = undressed || had_bd && states.iter().any(|(r, s, _)| r.group == "letsgo_world" && matches!(s, State::CanBeImproved(_) | State::Damaged));
    let mut bd_lines = Vec::new();
    if (due("Brilliant Diamond") || dresses) && !given_bdsp {
        let game = c.bdsp_game.as_ref().filter(|r| still_there(r, reader));
        let update_ok = c.bdsp_update.as_ref().is_none_or(|r| still_there(r, reader));
        let keys = c.keys.as_ref().filter(|r| still_there(r, reader));
        match (game, keys) {
            (Some(g), Some(k)) if update_ok => {
                out.bdsp = Some((g.path.clone(), c.bdsp_update.as_ref().map(|u| u.path.clone()), k.path.clone()));
            }
            _ => bd_lines.extend(notes::stale_line(&states, "Brilliant Diamond").or_else(|| dresses.then(|| UNDRESSED_LINE.to_string()))),
        }
    }
    if (due("Let's Go") || undressed && (out.bdsp.is_some() || given_bdsp)) && !given_letsgo {
        let game = c.letsgo_game.as_ref().filter(|r| still_there(r, reader));
        let update_ok = c.letsgo_update.as_ref().is_none_or(|r| still_there(r, reader));
        let keys = c.keys.as_ref().filter(|r| still_there(r, reader));
        match (game, keys) {
            (Some(g), Some(k)) if update_ok => {
                out.letsgo = Some((g.path.clone(), c.letsgo_update.as_ref().map(|u| u.path.clone()), k.path.clone()));
            }
            _ => out.missing.extend(notes::stale_line(&states, "Let's Go")),
        }
    }
    out.missing.extend(bd_lines);
    out
}

/// D-58: an update (no files chosen in this run) also adds again what it can from the remembered files.
/// Returns the plan and the lines for the end of the update. Files chosen in this run are never replaced.
pub fn with_remembered(mut plan: Plan) -> (Plan, Vec<String>) {
    let missing = add_remembered(&mut plan, &mut Direct);
    (plan, missing)
}

/// `with_remembered` on the plan itself, every file read through `reader`. Returns the lines for what could not be added.
pub fn add_remembered(plan: &mut Plan, reader: &mut impl Reader) -> Vec<String> {
    let r = ready_by(&plan.dir, reader, [plan.rom.is_some(), plan.letsgo.is_some(), plan.bdsp.is_some()]);
    let mut missing = r.missing;
    if plan.rom.is_none() {
        if let Some(path) = r.firered {
            match reader.read(&path, crate::files::identify_rom_counted) {
                Some(rom) => plan.rom = Some(rom),
                None => missing.extend(notes::stale_line(&notes::status(&plan.dir), "FireRed")),
            }
        }
    }
    if plan.letsgo.is_none() {
        if let Some((game, update, keys)) = r.letsgo {
            let found = (|| {
                Some(LetsGo {
                    game: reader.read(&game, crate::files::identify_nsp_counted)?,
                    update: match update {
                        Some(u) => Some(reader.read(&u, crate::files::identify_nsp_counted)?),
                        None => None,
                    },
                    keys: reader.read(&keys, crate::files::identify_keys_counted)?,
                })
            })();
            match found {
                Some(lg) => plan.letsgo = Some(lg),
                None => missing.extend(notes::stale_line(&notes::status(&plan.dir), "Let's Go")),
            }
        }
    }
    if plan.bdsp.is_none() {
        if let Some((game, update, keys)) = r.bdsp {
            let found = (|| {
                let update = match update {
                    Some(u) => Some(reader.read(&u, crate::files::identify_nsp_counted)?),
                    None => None,
                };
                Bdsp::checked(reader.read(&game, crate::files::identify_nsp_counted)?, update, reader.read(&keys, crate::files::identify_keys_counted)?).ok()
            })();
            match found {
                Some(bd) => plan.bdsp = Some(bd),
                None => missing.extend(notes::stale_line(&notes::status(&plan.dir), "Brilliant Diamond")),
            }
        }
    }
    plan.not_added_again = missing.clone();
    missing
}

/// The setup log's lines for what an update could not add again (BUG-6d8abaac).
pub fn not_added_log(lines: &[String]) -> Vec<String> {
    lines.iter().map(|l| format!("not added again: {l}")).collect()
}

/// The result file's field for the same lines: `,"not_added_again":[...]`, or nothing when there are none.
pub fn not_added_json(lines: &[String]) -> String {
    if lines.is_empty() {
        return String::new();
    }
    let items: Vec<String> = lines.iter().map(|l| serde_json::Value::String(l.clone()).to_string()).collect();
    format!(",\"not_added_again\":[{}]", items.join(","))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn install(name: &str) -> (crate::testdir::TestDir, PathBuf) {
        let guard = crate::testdir::TestDir::new(name);
        let dir = guard.path().to_path_buf();
        std::fs::write(dir.join(crate::system::GAME_EXE), b"MZ").unwrap();
        for f in ["assets/music", "assets/battle", "assets/models", "assets/letsgo"] {
            std::fs::create_dir_all(dir.join(f)).unwrap();
        }
        (guard, dir)
    }
    /// An item group's listing as Setup writes it, whole (nothing listed): a note that says the group was made with no listing beside it is a
    /// damaged group (notes.rs `files_missing`).
    fn item_listing(dir: &Path, group: &str) {
        let (file, text) = match group {
            "letsgo_items" => ("assets/letsgo_items/items.json", r#"{"items": {}, "ball_view": {"rotation": [0, 0, 0, 1], "fov": 0.5, "fill": 0.5, "balls": {}}}"#),
            _ => ("assets/items/icons/icons.json", r#"{"items": {}}"#),
        };
        std::fs::create_dir_all(dir.join(file).parent().unwrap()).unwrap();
        std::fs::write(dir.join(file), text).unwrap();
    }
    /// The notes of a FireRed import whose music group is at the number `music`: below the last number it is an older
    /// version's note (the number alone), at it the current one, above it a newer version's.
    fn firered_import(dir: &Path, music: u32) {
        let mut n = notes::note("firered_music", vec![], "");
        if music < n.recipe {
            n = n.made_before_rows(music);
        }
        n.recipe = music;
        notes::write(dir, &[n, notes::note("firered_battle", vec![], ""), notes::note("firered_items", vec![], "")]).unwrap();
        item_listing(dir, "firered_items");
    }

    #[test]
    fn remembered_files_round_trip_without_the_keys_fingerprint() {
        let (_g, dir) = install("choices-trip");
        let rom = dir.join("fr.gba");
        std::fs::write(&rom, vec![7u8; 4096]).unwrap();
        remember_firered(&dir, &rom).unwrap();
        let c = read(&dir);
        assert_eq!(c.firered.as_ref().map(|r| r.path.clone()), Some(rom.clone()));
        assert_eq!(c.firered.as_ref().and_then(|r| r.source.as_ref()).map(|s| s.size), Some(4096));
        assert!(c.keys.is_none());
        let text = std::fs::read_to_string(dir.join(FILE)).unwrap();
        assert!(!text.contains("\u{7}"), "no contents of the file");
        forget(&dir);
        assert!(!any(&dir));
        assert_eq!(read(&dir), Choices::default());
    }

    /// D-58: an older import whose file is unchanged is ready to add again; a changed or missing one gets
    /// the plain line; a current or newer import, and a folder that is not an install, get nothing.
    #[test]
    fn an_update_adds_again_only_older_imports_from_unchanged_files() {
        let (_g, dir) = install("choices-ready");
        let rom = dir.join("fr.gba");
        std::fs::write(&rom, vec![1u8; 4096]).unwrap();
        remember_firered(&dir, &rom).unwrap();
        // Current, whatever number the recipe has reached (the test broke when it was raised to 6): nothing to do.
        firered_import(&dir, notes::note("firered_music", vec![], "").recipe);
        assert_eq!(ready(&dir), Ready::default());
        // Older recipe, same file: ready, no line.
        firered_import(&dir, 1);
        let r = ready(&dir);
        assert_eq!(r.firered, Some(rom.clone()));
        assert!(r.missing.is_empty());
        // The file changed: not used, one plain line.
        std::fs::write(&rom, vec![2u8; 4096]).unwrap();
        let r = ready(&dir);
        assert_eq!(r.firered, None);
        // One plain line; what it lists grows with the recipe and is notes.rs's own test.
        assert_eq!(r.missing.len(), 1);
        assert_eq!(r.missing[0], "Added by an older version. Choose your files again to get everything this version changes.", "1.4.0 changes too much to list on two lines");
        // The file is gone: the same line.
        std::fs::remove_file(&rom).unwrap();
        assert_eq!(ready(&dir).missing.len(), 1);
        // Made by a newer version: left alone.
        firered_import(&dir, 99);
        assert_eq!(ready(&dir), Ready::default());
        // Not an install: nothing.
        std::fs::remove_file(dir.join(crate::system::GAME_EXE)).unwrap();
        firered_import(&dir, 1);
        assert_eq!(ready(&dir), Ready::default());
    }

    /// The last screen's "Repair the game" builds them: a note of the current version that names stopped places asks for Let's Go again.
    #[test]
    fn repair_adds_lets_go_again_over_places_left_unbuilt() {
        let (_g, dir) = install("choices-stopped");
        item_listing(&dir, "letsgo_items");
        let world = notes::with_stopped(notes::note("letsgo_world", vec![], ""), &[], None, vec!["t004pc01".into()]);
        notes::write(&dir, &[notes::note("letsgo_pokemon", vec![], ""), notes::note("letsgo_scenery", vec![], ""), notes::note("letsgo_items", vec![], ""), world]).unwrap();
        std::fs::create_dir_all(dir.join("assets/letsgo/world/zones")).unwrap();
        let (game, keys) = (dir.join("g.nsp"), dir.join("prod.keys"));
        for (p, b) in [(&game, 1u8), (&keys, 3)] {
            std::fs::write(p, vec![b; 2048]).unwrap();
        }
        write(&dir, &Choices { letsgo_game: remembered(&game, true), keys: remembered(&keys, false), ..Default::default() }).unwrap();
        assert_eq!(ready(&dir).letsgo, Some((game.clone(), None, keys.clone())));
    }

    /// A new install whose Let's Go import failed has no note of it: the files are remembered all the same, and the next update adds them, until an
    /// import of theirs ends well. A player who pressed Stop, and a source never chosen, are left alone.
    #[test]
    fn files_whose_import_failed_are_added_by_the_next_update() {
        let (_g, dir) = install("choices-unfinished");
        let (game, keys) = (dir.join("g.nsp"), dir.join("prod.keys"));
        for (p, b) in [(&game, 1u8), (&keys, 3)] {
            std::fs::write(p, vec![b; 2048]).unwrap();
        }
        let remember = |dir: &Path| {
            let c = Choices { letsgo_game: remembered(&game, true), keys: remembered(&keys, false), ..read(dir) };
            write(dir, &c)
        };
        after_import(&dir, "Let's Go", Err(crate::install::CANCELLED), remember).unwrap();
        assert_eq!((ready(&dir), any(&dir)), (Ready::default(), false), "Stop: nothing is remembered");
        after_import(&dir, "Let's Go", Err("Let's Go's trees could not be built"), remember).unwrap();
        assert_eq!(ready(&dir).letsgo, Some((game.clone(), None, keys.clone())));
        assert_eq!((ready(&dir).firered, ready(&dir).bdsp), (None, None));
        after_import(&dir, "Let's Go", Ok(()), remember).unwrap();
        assert_eq!(ready(&dir), Ready::default(), "it ended well: only an older note asks again");
        assert!(any(&dir));
    }

    /// Let's Go needs the game, its update (when one was used) and the keys file, all still there.
    #[test]
    fn lets_go_is_added_again_only_with_every_file_it_used() {
        let (_g, dir) = install("choices-letsgo");
        item_listing(&dir, "letsgo_items");
        let n = notes::note("letsgo_pokemon", vec![], "").made_before_rows(1);
        notes::write(&dir, &[n, notes::note("letsgo_items", vec![], "")]).unwrap();
        let (game, update, keys) = (dir.join("g.nsp"), dir.join("u.nsp"), dir.join("prod.keys"));
        for (p, b) in [(&game, 1u8), (&update, 2), (&keys, 3)] {
            std::fs::write(p, vec![b; 2048]).unwrap();
        }
        let c = Choices {
            letsgo_game: remembered(&game, true),
            letsgo_update: remembered(&update, true),
            keys: remembered(&keys, false),
            ..Default::default()
        };
        write(&dir, &c).unwrap();
        assert_eq!(ready(&dir).letsgo, Some((game.clone(), Some(update.clone()), keys.clone())));
        // The keys file may change (only its place is remembered); the update may not.
        std::fs::write(&keys, b"new keys").unwrap();
        assert!(ready(&dir).letsgo.is_some());
        std::fs::write(&update, vec![9u8; 2048]).unwrap();
        let r = ready(&dir);
        assert_eq!(r.letsgo, None);
        // the new letsgo_pokemon row (flier Megas get no stride, 1.2.0) is one more thing the older install lacks: its gain is added to the list, nothing else here changed.
        assert_eq!(r.missing, ["Added by an older version. Choose your files again to get everything this version changes."]);
    }

    /// A Brilliant Diamond group whose models are in the install: its note is the older recipe's (`older`) or the current one.
    fn bdsp_install(dir: &Path, older: bool) {
        std::fs::create_dir_all(dir.join("assets/models/bd0152")).unwrap();
        std::fs::write(dir.join("assets/models/bd0152/bd0152.glb"), b"glb").unwrap();
        std::fs::write(dir.join("assets/models/slice-models.json"), r#"[{"key": "chikorita", "file": "models/bd0152/bd0152.glb", "source": "bdsp"}]"#).unwrap();
        let n = notes::note("bdsp_pokemon", vec![], "");
        // Everything else is current, so only this group is a question.
        item_listing(dir, "letsgo_items");
        item_listing(dir, "firered_items");
        // (an install of today holds the made world's note too: without it, one with Let's Go's scenery is behind by the world)
        let others = ["letsgo_pokemon", "letsgo_world", "letsgo_scenery", "letsgo_people", "letsgo_items", "firered_music", "firered_battle", "firered_items"];
        let mut all: Vec<_> = others.iter().map(|g| notes::note(g, vec![], "")).collect();
        all.push(if older { n.made_before_rows(1) } else { n });
        notes::write(dir, &all).unwrap();
    }

    /// An install whose every group is current but, where `world_older`, the made world; with every Let's Go and Brilliant Diamond file
    /// remembered where `brilliant`, Let's Go's alone else. The files: Let's Go's game, Brilliant Diamond's game.
    fn world_install(dir: &Path, world_older: bool, brilliant: bool) -> (PathBuf, PathBuf) {
        bdsp_install(dir, false);
        if world_older {
            let others = ["letsgo_pokemon", "letsgo_scenery", "letsgo_people", "letsgo_items", "firered_music", "firered_battle", "firered_items", "bdsp_pokemon"];
            let mut all: Vec<_> = others.iter().map(|g| notes::note(g, vec![], "")).collect();
            all.push(notes::note("letsgo_world", vec![], "").made_before_rows(1));
            notes::write(dir, &all).unwrap();
        }
        std::fs::create_dir_all(dir.join("assets/letsgo/world")).unwrap();
        std::fs::write(dir.join("assets/letsgo/world/whole"), "").unwrap();
        let (lg, bd, keys) = (dir.join("g.nsp"), dir.join("bd.nsp"), dir.join("prod.keys"));
        for (p, b) in [(&lg, 1u8), (&bd, 2), (&keys, 3)] {
            std::fs::write(p, vec![b; 2048]).unwrap();
        }
        let mut c = Choices { letsgo_game: remembered(&lg, true), keys: remembered(&keys, false), ..Default::default() };
        if brilliant {
            c.bdsp_game = remembered(&bd, true);
        }
        write(dir, &c).unwrap();
        (lg, bd)
    }

    /// BUG-5e1a7c1c: 2.2.6 changed only maps; an update handed Brilliant Diamond's files over only for a group of its own, so the world
    /// was made again with no second dress on any added place.
    #[test]
    fn an_update_that_makes_the_world_again_is_handed_brilliant_diamonds_files() {
        let (_g, dir) = install("choices-world-due");
        let (lg, bd) = world_install(&dir, true, true);
        std::fs::write(dir.join("assets/letsgo/world/dressed"), "").unwrap();
        let r = ready(&dir);
        assert_eq!((r.letsgo.map(|f| f.0), r.bdsp.map(|f| f.0), r.missing), (Some(lg), Some(bd), vec![]));
    }

    #[test]
    fn a_whole_world_left_undressed_is_dressed_by_the_next_update() {
        let (_g, dir) = install("choices-world-undressed");
        let (lg, bd) = world_install(&dir, false, true);
        let r = ready(&dir);
        assert_eq!((r.letsgo.map(|f| f.0), r.bdsp.map(|f| f.0), r.missing), (Some(lg), Some(bd.clone()), vec![]));
        std::fs::write(dir.join("assets/letsgo/world/dressed"), "").unwrap();
        assert_eq!(ready(&dir), Ready::default(), "dressed: nothing to do");
        // Gone: nothing is read, and one line says what stays undressed.
        std::fs::remove_file(dir.join("assets/letsgo/world/dressed")).unwrap();
        std::fs::remove_file(&bd).unwrap();
        let r = ready(&dir);
        assert_eq!((&r.letsgo, &r.bdsp, r.missing.len()), (&None, &None, 1), "{:?}", r.missing);
        assert!(r.missing[0].contains("Brilliant Diamond"), "{:?}", r.missing);
    }

    #[test]
    fn a_player_without_brilliant_diamond_is_handed_nothing_of_it() {
        let (_g, dir) = install("choices-world-plain");
        world_install(&dir, false, false);
        assert_eq!(ready(&dir), Ready::default());
    }

    /// BUG-6d8abaac (1.3.1): an update that is GIVEN the Brilliant Diamond files in the run makes the models from them, so it has no
    /// "Added by an older version" line for them, though nothing is remembered yet; a source it was not given still has its line.
    #[test]
    fn an_update_given_the_brilliant_diamond_files_has_no_line_for_them() {
        let (_g, dir) = install("choices-bd-given");
        bdsp_install(&dir, true);
        let source = crate::payload::Source::locate(Some(dir.join("none.zip"))).unwrap();
        let mut plan = crate::install::Plan { dir: dir.clone(), start_menu: false, desktop: false, leave_shortcuts: true, register: false, registry: crate::system::Registry::real(), rom: None, letsgo: None, bdsp: None, again: Default::default(), fullscreen: None, source, not_added_again: Vec::new() };
        let (_, missing) = with_remembered(plan.clone());
        assert_eq!(missing.len(), 1, "given nothing, the line stays: {missing:?}");
        let nsp = |name: &str, update: bool| crate::files::Nsp { path: name.into(), game: crate::files::Game::BrilliantDiamond, update, rights_id: [0; 16], title_key: [0; 16], program: crate::files::Entry { name: "p.nca".into(), offset: 0, size: 1 }, version: None };
        plan.bdsp = Some(crate::install::Bdsp { game: nsp("bd.nsp", false), update: Some(nsp("bd-update.nsp", true)), keys: crate::files::Keys { path: "prod.keys".into(), count: 2 } });
        let (_, missing) = with_remembered(plan);
        assert!(missing.is_empty(), "given the files, no line: {missing:?}");
    }

    /// BUG-6d8abaac: Setup remembers the Brilliant Diamond game and update, and keeps the keys file.
    #[test]
    fn the_brilliant_diamond_files_are_remembered_beside_the_others() {
        let (_g, dir) = install("choices-bd-trip");
        let (game, update) = (dir.join("bd.nsp"), dir.join("bd-update.nsp"));
        for (p, b) in [(&game, 1u8), (&update, 2)] {
            std::fs::write(p, vec![b; 2048]).unwrap();
        }
        let mut c = read(&dir);
        c.bdsp_game = remembered(&game, true);
        c.bdsp_update = remembered(&update, true);
        write(&dir, &c).unwrap();
        let c = read(&dir);
        assert_eq!(c.bdsp_game.as_ref().map(|r| r.path.clone()), Some(game));
        assert_eq!(c.bdsp_update.as_ref().and_then(|r| r.source.as_ref()).map(|s| s.size), Some(2048));
        // An older setup-choices.json has neither field: nothing remembered, no failure.
        std::fs::write(dir.join(FILE), r#"{"firered": null, "letsgo_game": null, "letsgo_update": null, "keys": null}"#).unwrap();
        assert_eq!(read(&dir), Choices::default());
    }

    /// BUG-6d8abaac: an update asks about Brilliant Diamond too. Older group + remembered unchanged files: added again with no
    /// question. Older group + nothing remembered (every install up to 1.2.0): the plain line, so the log says "not added again".
    #[test]
    fn an_update_adds_brilliant_diamond_again_from_remembered_files_or_says_it_cannot() {
        let (_g, dir) = install("choices-bd-ready");
        bdsp_install(&dir, true);
        // Nothing remembered: not added, and one line naming what it would gain.
        let r = ready(&dir);
        assert_eq!(r.bdsp, None);
        assert_eq!(r.missing.len(), 1, "{:?}", r.missing);
        assert!(r.missing[0].starts_with("Added by an older version. Choose your files again to get "), "{:?}", r.missing);
        let (game, update, keys) = (dir.join("bd.nsp"), dir.join("bd-update.nsp"), dir.join("prod.keys"));
        for (p, b) in [(&game, 1u8), (&update, 2), (&keys, 3)] {
            std::fs::write(p, vec![b; 2048]).unwrap();
        }
        let c = Choices { bdsp_game: remembered(&game, true), bdsp_update: remembered(&update, true), keys: remembered(&keys, false), ..Default::default() };
        write(&dir, &c).unwrap();
        let r = ready(&dir);
        assert_eq!(r.bdsp, Some((game.clone(), Some(update.clone()), keys.clone())));
        assert!(r.missing.is_empty(), "{:?}", r.missing);
        assert_eq!(r.letsgo, None, "Let's Go is not older");
        // The update file changed: not used, the line again. The keys file may change.
        std::fs::write(&keys, b"new keys").unwrap();
        assert!(ready(&dir).bdsp.is_some());
        std::fs::write(&update, vec![9u8; 2048]).unwrap();
        let r = ready(&dir);
        assert_eq!((r.bdsp, r.missing.len()), (None, 1));
        // Current: nothing to do, whatever is remembered.
        bdsp_install(&dir, false);
        assert_eq!(ready(&dir), Ready::default());
        // Files that are there but are not Brilliant Diamond's: the update does not stop, and says so in the same line.
        bdsp_install(&dir, true);
        std::fs::write(&update, vec![2u8; 2048]).unwrap();
        let source = crate::payload::Source::locate(Some(dir.join("none.zip"))).unwrap();
        let plan = crate::install::Plan { dir: dir.clone(), start_menu: false, desktop: false, leave_shortcuts: true, register: false, registry: crate::system::Registry::real(), rom: None, letsgo: None, bdsp: None, again: Default::default(), fullscreen: None, source, not_added_again: Vec::new() };
        let (plan, missing) = with_remembered(plan);
        assert!(plan.bdsp.is_none());
        assert_eq!(missing.len(), 1, "{missing:?}");
        // The plan carries the line so the install writes it to the setup log (1.2.1's update printed it to a temp file and the window only).
        assert_eq!(plan.not_added_again, missing);
    }

    /// 1.2.1's update on an install with no remembered Brilliant Diamond files was judged right and said nothing in setup-log.txt or the result: the
    /// lines go into the log as "not added again: ..." and into the result as a list.
    #[test]
    fn what_an_update_could_not_add_again_is_in_the_setup_log_and_the_result() {
        let lines = vec!["Added by an older version. Choose your files again to get NINCADA, \"CRADILY\".".to_string(), "Second.".to_string()];
        assert_eq!(not_added_log(&lines), ["not added again: Added by an older version. Choose your files again to get NINCADA, \"CRADILY\".", "not added again: Second."]);
        assert_eq!(not_added_json(&lines), ",\"not_added_again\":[\"Added by an older version. Choose your files again to get NINCADA, \\\"CRADILY\\\".\",\"Second.\"]");
        assert!(serde_json::from_str::<serde_json::Value>(&format!("{{\"ok\":true{}}}", not_added_json(&lines))).is_ok(), "the result stays valid JSON");
        assert_eq!(not_added_log(&[]), Vec::<String>::new());
        assert_eq!(not_added_json(&[]), "", "no lines, no field: a result with nothing to say is as it was");
    }

    /// 0.7.4 changed the scenery's recipe and not only the Pokémon's: an update adds Let's Go again when the
    /// scenery alone is older, and names the scenery's gains, not the Pokémon's, when a file has moved.
    #[test]
    fn scenery_made_by_an_older_version_is_added_again_by_an_update() {
        let (_g, dir) = install("choices-scenery");
        item_listing(&dir, "letsgo_items");
        // (every note list below holds the made world's: an install with the scenery and without it is behind by the world)
        let scenery = notes::note("letsgo_scenery", vec![], "").made_before_rows(2);
        notes::write(&dir, &[notes::note("letsgo_pokemon", vec![], ""), notes::note("letsgo_world", vec![], ""), notes::note("letsgo_items", vec![], ""), scenery]).unwrap();
        let (game, keys) = (dir.join("g.nsp"), dir.join("prod.keys"));
        for (p, b) in [(&game, 1u8), (&keys, 3)] {
            std::fs::write(p, vec![b; 2048]).unwrap();
        }
        let c = Choices { letsgo_game: remembered(&game, true), keys: remembered(&keys, false), ..Default::default() };
        write(&dir, &c).unwrap();
        // The Pokémon are current, the scenery is older, the files are where they were: added again, no line.
        let r = ready(&dir);
        assert_eq!(r.letsgo, Some((game.clone(), None, keys.clone())));
        assert!(r.missing.is_empty(), "{:?}", r.missing);
        // The game file has moved: nothing is added, and one line says so.
        std::fs::remove_file(&game).unwrap();
        let r = ready(&dir);
        assert_eq!(r.letsgo, None);
        assert_eq!(r.missing.len(), 1, "{:?}", r.missing);
        assert_eq!(r.missing[0], "Added by an older version. Choose your files again to get everything this version changes.");
        // Both current: an update has nothing to add.
        std::fs::write(&game, vec![1u8; 2048]).unwrap();
        notes::write(&dir, &[notes::note("letsgo_pokemon", vec![], ""), notes::note("letsgo_world", vec![], ""), notes::note("letsgo_scenery", vec![], ""), notes::note("letsgo_items", vec![], "")]).unwrap();
        assert_eq!(ready(&dir), Ready::default());
    }

    /// MR-8: 0.7.4 made the people with rules counted only for Pokémon (the player's eyes cut out). People made by
    /// recipe 1 are added again by an update, and the line names the people's gains, not the Pokémon's: the eyes
    /// (recipe 2, 0.7.5), Let's Go's model of everyone (recipe 3, BL-3109) and the real balls (recipe 4, 0.11.0 W-2) and trainers that throw their balls in battle (recipe 5); people made by recipe 2 gain the latter three.
    #[test]
    fn people_made_by_an_older_version_are_added_again_by_an_update() {
        let (_g, dir) = install("choices-people");
        item_listing(&dir, "letsgo_items");
        let people = notes::note("letsgo_people", vec![], "").made_before_rows(1);
        notes::write(&dir, &[notes::note("letsgo_pokemon", vec![], ""), notes::note("letsgo_world", vec![], ""), notes::note("letsgo_scenery", vec![], ""), notes::note("letsgo_items", vec![], ""), people]).unwrap();
        let (game, keys) = (dir.join("g.nsp"), dir.join("prod.keys"));
        for (p, b) in [(&game, 1u8), (&keys, 3)] {
            std::fs::write(p, vec![b; 2048]).unwrap();
        }
        let c = Choices { letsgo_game: remembered(&game, true), keys: remembered(&keys, false), ..Default::default() };
        write(&dir, &c).unwrap();
        let r = ready(&dir);
        assert_eq!(r.letsgo, Some((game.clone(), None, keys.clone())));
        assert!(r.missing.is_empty(), "{:?}", r.missing);
        std::fs::remove_file(&game).unwrap();
        let r = ready(&dir);
        // The line is made of the rows' own words, read from the table (its form, two rows' worth, is notes' a_gain_many_rows_name_is_said_once).
        let line = |after: u32| {
            let people = notes::recipes().into_iter().find(|r| r.group == "letsgo_people").unwrap();
            let rows: Vec<notes::Row> = people.rows.iter().filter(|r| r.was.map_or(true, |was| was > after)).cloned().collect();
            assert!(!rows.is_empty() && rows.iter().all(|r| r.gains.is_some()));
            notes::stale_line(&[(people, notes::State::CanBeImproved(rows), after)], "Let's Go").unwrap()
        };
        assert_eq!(r.missing, [line(1)]);
        let people = notes::note("letsgo_people", vec![], "").made_before_rows(2);
        notes::write(&dir, &[notes::note("letsgo_pokemon", vec![], ""), notes::note("letsgo_world", vec![], ""), notes::note("letsgo_scenery", vec![], ""), notes::note("letsgo_items", vec![], ""), people]).unwrap();
        assert_eq!(ready(&dir).missing, [line(2)]);
        std::fs::write(&game, vec![1u8; 2048]).unwrap();
        notes::write(&dir, &[notes::note("letsgo_pokemon", vec![], ""), notes::note("letsgo_world", vec![], ""), notes::note("letsgo_scenery", vec![], ""), notes::note("letsgo_people", vec![], ""), notes::note("letsgo_items", vec![], "")]).unwrap();
        assert_eq!(ready(&dir), Ready::default());
    }
}

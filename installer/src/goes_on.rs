//! D-1426: a Setup that was stopped goes on from every map, room and model that is whole. What a stopped run was making (the scenery folder, and the
//! models, move effects and items folders where they hold records) is kept in the install's `.setup-cache/letsgo-made`, with a stamp (these game
//! files, what was asked for, the recipe rows this Setup holds), and handed to the next run from the same files that asks for at least as much.
//! D-1457: a newer Setup takes it too, as an unfinished install of its version: what a row added since then names is made again, the rest is taken. Which maps and rooms of the scenery are whole is the
//! importer's to say (tools/letsgo/goes_on.py). Of the other folders only what a record names, at the recorded sizes, is handed back.
//! Brilliant Diamond's importer writes straight into the install's `assets/models`, so its records (`bd-*`) stay there: a half-made run leaves whole
//! kind folders that `slice-models.json`, written at the end, does not list yet, and the next run takes each kind its record names.

use crate::notes::{recipes, Recipe, Row};
use std::path::{Path, PathBuf};

/// In the work folder while the scripts run: the install's folder on the first line, the stamp after it. Gone once they have ended well.
const MARKER: &str = "goes-on.txt";

fn kept(install: &Path) -> PathBuf {
    install.join(crate::romfs_cache::FOLDER).join("letsgo-made")
}

fn assets(work: &Path) -> PathBuf {
    ["importer", "repo", "rust-prototype", "assets"].iter().fold(work.to_path_buf(), |p, s| p.join(s))
}

/// The folders beside the scenery that the importers record piece by piece.
const PIECES: [&str; 3] = ["models", "letsgo_effects", "letsgo_items"];
/// Where a folder's records are, and the file that says what Brilliant Diamond's were made for.
const RECORDS: &str = ".made";
const BD_STAMP: &str = "bd.stamp";
/// In the scenery folder handed back: the maps the rows added since it was made name (tools/letsgo/goes_on.py reads it).
const REMAKE: &str = ".remake.json";

/// What a kept folder was made for, and the recipe rows of the Setup that made it.
pub fn stamp(game_files: &str, scripts: &[&str], field_maps: Option<&str>, rooms: Option<&str>) -> String {
    stamp_of(&recipes(), game_files, scripts, field_maps, rooms)
}

fn stamp_of(table: &[Recipe], game_files: &str, scripts: &[&str], field_maps: Option<&str>, rooms: Option<&str>) -> String {
    format!("game={game_files}\nscripts={}\nmaps={}\nrooms={}\nrows={}\n", scripts.join(","), field_maps.unwrap_or("*"), rooms.unwrap_or("*"), row_ids(table))
}

fn row_ids(table: &[Recipe]) -> serde_json::Value {
    table.iter().map(|r| (r.group.clone(), r.rows.iter().map(|row| row.id.clone()).collect::<Vec<_>>().into())).collect::<serde_json::Map<_, _>>().into()
}

fn line<'a>(stamp: &'a str, name: &str) -> Option<&'a str> {
    stamp.lines().find_map(|l| l.strip_prefix(name)?.strip_prefix('='))
}

/// `now` asks for everything `kept` did ("*" is everything).
fn covers(now: &str, kept: &str) -> bool {
    now == "*" || (kept != "*" && kept.split(',').all(|k| now.split(',').any(|n| n == k)))
}

/// The rows of each group that the Setup which wrote `rows` did not hold. None when it held a row this one lacks (it is newer than this one).
fn rows_since<'a>(table: &'a [Recipe], rows: &str) -> Option<Vec<(&'a str, Vec<&'a Row>)>> {
    let had: serde_json::Value = serde_json::from_str(rows).ok()?;
    let held = |group: &str| had[group].as_array().into_iter().flatten().filter_map(|v| v.as_str()).collect::<Vec<_>>();
    let newer = had.as_object()?.keys().any(|g| held(g).iter().any(|id| !table.iter().any(|r| &r.group == g && r.rows.iter().any(|row| row.id == *id))));
    (!newer).then(|| {
        table.iter().map(|r| (r.group.as_str(), r.rows.iter().filter(|row| !held(&r.group).contains(&row.id.as_str())).collect::<Vec<_>>())).filter(|(_, rows)| !rows.is_empty()).collect()
    })
}

/// What of a kept folder the rows added since it was made say to make again.
#[derive(Debug, Default, PartialEq)]
struct Again {
    /// Map ids; `*` is every map.
    maps: Vec<String>,
    /// Room names; `*` is every room.
    rooms: Vec<String>,
    /// Whole folders of pieces.
    folders: Vec<&'static str>,
    /// Places of the world a newer row names: their records go. A row for every place adds none: the maker makes again what differs.
    world: Vec<String>,
}

/// None: the kept folder was made for something else, and is not used.
fn again(table: &[Recipe], kept: &str, now: &str) -> Option<Again> {
    let both = |name: &str| Some((line(kept, name)?, line(now, name)?));
    let (old_game, game) = both("game")?;
    let (old_scripts, scripts) = both("scripts")?;
    let (old_maps, maps) = both("maps")?;
    let (old_rooms, rooms) = both("rooms")?;
    if old_game != game || !covers(scripts, old_scripts) || !covers(maps, old_maps) || !covers(rooms, old_rooms) {
        return None;
    }
    let mut out = Again::default();
    for (group, rows) in rows_since(table, line(kept, "rows")?)? {
        for row in rows.iter().filter(|row| !matches!(row.areas.as_slice(), [a] if a == "none")) {
            let whole = row.areas.is_empty() || row.areas.iter().any(|a| a == "all");
            let named = |list: &mut Vec<String>| {
                if whole {
                    list.push("*".into());
                } else {
                    // The scenery's other stages (kit, battle, spawns) have no record: they are made by every run.
                    list.extend(row.areas.iter().filter(|a| !matches!(a.as_str(), "kit" | "battle" | "spawns")).cloned());
                }
            };
            match group {
                "letsgo_scenery" => named(&mut out.maps),
                "letsgo_rooms" => named(&mut out.rooms),
                "letsgo_world" if !whole => out.world.extend(row.areas.iter().cloned()),
                // A row of these names no piece: their whole folder is made again.
                "letsgo_people" | "letsgo_pokemon" => out.folders.push("models"),
                "letsgo_effects" => out.folders.push("letsgo_effects"),
                "letsgo_items" => out.folders.push("letsgo_items"),
                _ => {}
            }
        }
    }
    Some(out)
}

/// The scripts are about to run over the work folder's scenery: from here a stop keeps it.
pub fn begin(work: &Path, install: &Path, stamp: &str) {
    let _ = std::fs::write(work.join(MARKER), format!("{}\n{stamp}", install.display()));
}

/// The scripts ended well, ahead of the copy into the game: the records of Let's Go's importers do not go into it. Brilliant Diamond's, carried
/// in the models folder, do: its import comes next.
pub fn strip(work: &Path) {
    let made = assets(work);
    let _ = std::fs::remove_dir_all(made.join("letsgo").join("rooms").join(RECORDS));
    for folder in ["letsgo_effects", "letsgo_items"] {
        let _ = std::fs::remove_dir_all(made.join(folder).join(RECORDS));
    }
    remove_records(&made.join("models"), "lg-");
}

/// What the scripts made is in the game: nothing is kept.
pub fn end(work: &Path, install: &Path) {
    let _ = std::fs::remove_file(work.join(MARKER));
    let _ = std::fs::remove_dir_all(kept(install));
}

/// Moves what a stopped run's work folder holds into the install, ahead of the work folder's removal. Nothing is done for a folder whose
/// scripts were not running, or for an install without its `.setup-cache` (an uninstalled one must not be written into).
pub fn keep(work: &Path) {
    let Ok(text) = std::fs::read_to_string(work.join(MARKER)) else { return };
    let Some((install, stamp)) = text.split_once('\n') else { return };
    let (install, made) = (Path::new(install), assets(work));
    let folders: Vec<&str> = std::iter::once("letsgo").filter(|f| made.join(f).is_dir()).chain(PIECES.into_iter().filter(|f| made.join(f).join(RECORDS).is_dir())).collect();
    if folders.is_empty() || !install.join(crate::romfs_cache::FOLDER).is_dir() {
        return;
    }
    let root = kept(install);
    let _ = std::fs::remove_dir_all(&root);
    // The stamp is written last: a copy that stops halfway leaves a folder no run takes.
    if std::fs::create_dir_all(&root).is_ok() && folders.iter().all(|f| move_folder(&made.join(f), &root.join(f))) {
        let tmp = root.join("stamp.tmp");
        let _ = std::fs::write(&tmp, stamp).and_then(|()| std::fs::rename(&tmp, root.join("stamp.txt")));
    }
    let _ = std::fs::remove_file(work.join(MARKER));
}

/// What a kept folder gives a run with this stamp; None when it gives nothing.
fn ours(install: &Path, stamp: &str) -> Option<Again> {
    again(&recipes(), &std::fs::read_to_string(kept(install).join("stamp.txt")).ok()?, stamp)
}

/// Whether the scenery a run with this stamp will be handed is kept: the game's own need not be copied for it.
pub fn has_scenery(install: &Path, stamp: &str) -> bool {
    ours(install, stamp).is_some() && kept(install).join("letsgo").is_dir()
}

/// Hands a stopped run's work to this one, in `into` (the work folder's assets): the scenery folder takes the place of what is there, and every
/// whole recorded piece is put over its folder. Whatever is kept is gone afterwards. True when anything was taken.
pub fn take(install: &Path, stamp: &str, into: &Path) -> bool {
    let again = ours(install, stamp);
    take_as(install, again, into)
}

fn take_as(install: &Path, again: Option<Again>, into: &Path) -> bool {
    let root = kept(install);
    let mut taken = false;
    if let Some(again) = again {
        if root.join("letsgo").is_dir() {
            let scenery = into.join("letsgo");
            let _ = std::fs::remove_dir_all(&scenery);
            taken = std::fs::create_dir_all(into).is_ok() && move_folder(&root.join("letsgo"), &scenery);
            let rooms = scenery.join("rooms");
            for name in &again.rooms {
                if name == "*" {
                    remove_records(&rooms, "");
                } else {
                    let _ = std::fs::remove_file(rooms.join(RECORDS).join(format!("{name}.json")));
                }
            }
            for name in &again.world {
                let _ = std::fs::remove_file(scenery.join("world").join(RECORDS).join(format!("{name}.json")));
            }
            // The importer forgets these maps' keys itself, after it has put back what a stopped step changed (goes_on.py).
            if !again.maps.is_empty() && std::fs::write(scenery.join(REMAKE), serde_json::json!(again.maps).to_string()).is_err() {
                let _ = std::fs::remove_dir_all(&scenery);
                taken = false;
            }
        }
        for folder in PIECES.into_iter().filter(|f| !again.folders.contains(f)) {
            // The models folder holds copies of Brilliant Diamond's records too; theirs is the game's own folder, so only Let's Go's are handed.
            let prefix = if folder == "models" { "lg-" } else { "" };
            taken |= hand_over(&root.join(folder), &into.join(folder), prefix) > 0;
        }
    }
    let _ = std::fs::remove_dir_all(&root);
    taken
}

/// The records in `folder` whose name starts with `prefix`.
fn records(folder: &Path, prefix: &str) -> Vec<PathBuf> {
    let Ok(entries) = std::fs::read_dir(folder.join(RECORDS)) else { return Vec::new() };
    entries
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.file_name().and_then(|n| n.to_str()).is_some_and(|n| n.starts_with(prefix) && n.ends_with(".json")))
        .collect()
}

fn remove_records(folder: &Path, prefix: &str) {
    for record in records(folder, prefix) {
        let _ = std::fs::remove_file(record);
    }
    // Goes only when empty.
    let _ = std::fs::remove_dir(folder.join(RECORDS));
}

/// The files a record names, when every one is there at its recorded size (tools/letsgo/goes_on.py writes it).
fn whole_files(folder: &Path, record: &Path) -> Option<Vec<PathBuf>> {
    let record: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(record).ok()?).ok()?;
    record["sizes"].as_object()?.iter().map(|(file, size)| {
        let file = PathBuf::from(file);
        let inside = file.components().all(|c| matches!(c, std::path::Component::Normal(_)));
        (inside && std::fs::metadata(folder.join(&file)).is_ok_and(|m| Some(m.len()) == size.as_u64())).then_some(file)
    }).collect()
}

/// Copies every whole recorded piece of `from` (records starting with `prefix`) into `to`, its record after its files. Returns how many.
fn hand_over(from: &Path, to: &Path, prefix: &str) -> usize {
    let put = |file: &Path| {
        let into = to.join(file);
        into.parent().is_some_and(|p| std::fs::create_dir_all(p).is_ok()) && std::fs::copy(from.join(file), into).is_ok()
    };
    records(from, prefix)
        .iter()
        .filter(|record| {
            let Some(files) = whole_files(from, record) else { return false };
            let name = record.file_name().unwrap_or_default();
            files.iter().all(|f| put(f)) && put(&Path::new(RECORDS).join(name))
        })
        .count()
}

/// Brilliant Diamond's records and what they name, from the game's models folder into the work copy that is about to replace it.
pub fn carry_bd(game: &Path, work: &Path) {
    if hand_over(game, work, "bd-") > 0 {
        let _ = std::fs::copy(game.join(RECORDS).join(BD_STAMP), work.join(RECORDS).join(BD_STAMP));
    }
}

/// Brilliant Diamond's importer is about to write into the game: records made from other game files are removed, and those the rows added since
/// they were made name (D-1457).
pub fn bd_begin(install: &Path, files: &str) {
    bd_begin_of(&recipes(), install, files);
}

fn bd_begin_of(table: &[Recipe], install: &Path, files: &str) {
    let models = install.join("assets").join("models");
    let file = models.join(RECORDS).join(BD_STAMP);
    let stamp = format!("files={files}\nrows={}\n", row_ids(table));
    let held = std::fs::read_to_string(&file).unwrap_or_default();
    let since = line(&held, "files").filter(|f| *f == files).and_then(|_| rows_since(table, line(&held, "rows")?));
    let Some(since) = since else {
        remove_records(&models, "bd-");
        let _ = std::fs::create_dir_all(models.join(RECORDS)).and_then(|()| std::fs::write(&file, stamp));
        return;
    };
    for area in since.iter().filter(|(group, _)| *group == "bdsp_pokemon").flat_map(|(_, rows)| rows).flat_map(|row| &row.areas) {
        match area.parse::<u32>() {
            Ok(kind) => records(&models, &format!("bd-bd{kind:04}")).iter().for_each(|r| {
                let _ = std::fs::remove_file(r);
            }),
            // These change nothing already made.
            Err(_) if matches!(area.as_str(), "none" | "numbers" | "moves") => {}
            Err(_) => remove_records(&models, "bd-"),
        }
    }
    let _ = std::fs::create_dir_all(models.join(RECORDS)).and_then(|()| std::fs::write(&file, stamp));
}

/// It ended well: its records leave the game.
pub fn bd_end(install: &Path) {
    let models = install.join("assets").join("models");
    let _ = std::fs::remove_file(models.join(RECORDS).join(BD_STAMP));
    remove_records(&models, "bd-");
}

/// By a rename on one drive, else by a copy; a copy that fails leaves nothing behind.
fn move_folder(from: &Path, to: &Path) -> bool {
    if std::fs::rename(from, to).is_ok() {
        return true;
    }
    let copied = crate::system::copy_dir(from, to).is_ok();
    if !copied {
        let _ = std::fs::remove_dir_all(to);
    }
    copied
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testdir::TestDir;
    use std::fs;

    fn folders(t: &TestDir) -> (PathBuf, PathBuf, PathBuf) {
        let (install, work) = (t.path().join("install"), t.path().join("work"));
        fs::create_dir_all(install.join(crate::romfs_cache::FOLDER)).unwrap();
        let scenery = assets(&work).join("letsgo");
        fs::create_dir_all(scenery.join("rooms/.made")).unwrap();
        fs::write(scenery.join("pallet_0.glb"), b"whole map").unwrap();
        fs::write(scenery.join("rooms/.made/bedroom.json"), b"{}").unwrap();
        (install, work, scenery)
    }

    #[test]
    fn a_stop_keeps_the_scenery_and_the_same_run_takes_it_up() {
        let t = TestDir::new("goes-on");
        let (install, work, _) = folders(&t);
        let s = stamp("game", &["a.py"], None, None);
        begin(&work, &install, &s);
        keep(&work);
        let next = t.path().join("next");
        assert!(has_scenery(&install, &s));
        assert!(take(&install, &s, &next));
        let into = next.join("letsgo");
        assert_eq!(fs::read(into.join("pallet_0.glb")).unwrap(), b"whole map");
        assert!(into.join("rooms/.made/bedroom.json").is_file(), "the importer reads its records");
        assert!(!kept(&install).exists(), "handed over once");
    }

    /// Brilliant Diamond's records have one home, the game's own models folder: a copy of them that went into the kept folder with Let's Go's is
    /// never laid back over the game's, which may be newer by then.
    #[test]
    fn a_kept_copy_of_brilliant_diamonds_records_is_not_laid_back() {
        let t = TestDir::new("goes-on-bd-copy");
        let (install, work, _) = folders(&t);
        let models = assets(&work).join("models");
        fs::create_dir_all(models.join(RECORDS)).unwrap();
        for name in ["lg-pm0001", "bd-bd0152"] {
            fs::write(models.join(format!("{name}.glb")), b"x").unwrap();
            fs::write(models.join(RECORDS).join(format!("{name}.json")), format!("{{\"sizes\": {{\"{name}.glb\": 1}}}}")).unwrap();
        }
        let s = stamp("game", &["a.py"], None, None);
        begin(&work, &install, &s);
        keep(&work);
        let next = t.path().join("next");
        assert!(take(&install, &s, &next));
        assert!(next.join("models/lg-pm0001.glb").is_file());
        assert!(!next.join("models/bd-bd0152.glb").exists() && !next.join("models").join(RECORDS).join("bd-bd0152.json").exists());
    }

    #[test]
    fn another_setup_game_or_choice_does_not_take_it_and_it_is_removed() {
        let t = TestDir::new("goes-on-stamp");
        let (install, work, _) = folders(&t);
        begin(&work, &install, &stamp("game", &["a.py"], None, None));
        keep(&work);
        let into = t.path().join("next");
        assert!(!take(&install, &stamp("other game", &["a.py"], None, None), &into));
        assert!(!into.exists() && !kept(&install).exists());
        assert_ne!(stamp("g", &["a.py"], None, None), stamp("g", &["a.py"], Some("pallet"), None));
    }

    #[test]
    fn a_folder_the_scripts_never_ran_over_is_not_kept() {
        let t = TestDir::new("goes-on-half-copy");
        let (install, work, scenery) = folders(&t);
        keep(&work);
        assert!(scenery.is_dir() && !kept(&install).exists(), "stopped while the game's files were being copied");
    }

    #[test]
    fn a_keep_that_stopped_before_its_stamp_is_taken_by_no_run() {
        let t = TestDir::new("goes-on-no-stamp");
        let (install, _, _) = folders(&t);
        fs::create_dir_all(kept(&install).join("letsgo")).unwrap();
        assert!(!take(&install, &stamp("game", &[], None, None), &t.path().join("next")));
    }

    #[test]
    fn a_run_that_ended_well_leaves_nothing_and_no_record_goes_into_the_game() {
        let t = TestDir::new("goes-on-end");
        let (install, work, scenery) = folders(&t);
        begin(&work, &install, "s");
        fs::create_dir_all(kept(&install)).unwrap();
        strip(&work);
        end(&work, &install);
        assert!(!scenery.join("rooms/.made").exists() && !kept(&install).exists());
        keep(&work);
        assert!(scenery.is_dir() && !kept(&install).exists());
    }

    /// A piece as tools/letsgo/goes_on.py records it: the files, then `.made/<name>.json` with their sizes.
    fn piece(folder: &Path, name: &str, files: &[(&str, &str)]) {
        let mut sizes = serde_json::Map::new();
        for (file, text) in files {
            let path = folder.join(file);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, text).unwrap();
            sizes.insert(file.to_string(), text.len().into());
        }
        fs::create_dir_all(folder.join(RECORDS)).unwrap();
        fs::write(folder.join(RECORDS).join(format!("{name}.json")), serde_json::json!({"made": {}, "sizes": sizes}).to_string()).unwrap();
    }

    #[test]
    fn a_stop_keeps_the_recorded_models_effects_and_items_and_only_the_whole_ones_come_back() {
        let t = TestDir::new("goes-on-pieces");
        let (install, work, _) = folders(&t);
        let made = assets(&work);
        piece(&made.join("models"), "lg-a", &[("a/a.glb", "pokemon a")]);
        piece(&made.join("models"), "lg-b", &[("b/b.glb", "pokemon b")]);
        fs::write(made.join("models/b/b.glb"), "half").unwrap();
        fs::write(made.join("models/slice-models.json"), "[{\"key\":").unwrap();
        fs::create_dir_all(made.join("models/c")).unwrap();
        fs::write(made.join("models/c/c.glb"), "no record").unwrap();
        piece(&made.join("letsgo_effects"), "lg-ember", &[("ember.png", "fire")]);
        fs::create_dir_all(made.join("letsgo_items")).unwrap();
        fs::write(made.join("letsgo_items/x.png"), "no records at all").unwrap();
        let s = stamp("game", &[], None, None);
        begin(&work, &install, &s);
        keep(&work);
        assert!(!kept(&install).join("letsgo_items").exists(), "a folder with no record is not kept");

        let next = t.path().join("next");
        fs::create_dir_all(next.join("models")).unwrap();
        fs::write(next.join("models/slice-models.json"), "the game's list").unwrap();
        assert!(take(&install, &s, &next));
        assert_eq!(fs::read(next.join("models/a/a.glb")).unwrap(), b"pokemon a");
        assert!(next.join("models/.made/lg-a.json").is_file() && next.join("letsgo_effects/ember.png").is_file());
        assert!(!next.join("models/b").exists() && !next.join("models/.made/lg-b.json").exists(), "half written: made again");
        assert!(!next.join("models/c").exists());
        assert_eq!(fs::read_to_string(next.join("models/slice-models.json")).unwrap(), "the game's list");
        assert!(!kept(&install).exists());
    }

    #[test]
    fn a_run_of_the_pokemon_alone_keeps_what_it_made() {
        let t = TestDir::new("goes-on-no-scenery");
        let (install, work) = (t.path().join("install"), t.path().join("work"));
        fs::create_dir_all(install.join(crate::romfs_cache::FOLDER)).unwrap();
        piece(&assets(&work).join("models"), "lg-a", &[("a/a.glb", "a")]);
        let s = stamp("game", &[], None, None);
        begin(&work, &install, &s);
        keep(&work);
        assert!(!has_scenery(&install, &s));
        assert!(take(&install, &s, &t.path().join("next")));
        assert!(t.path().join("next/models/a/a.glb").is_file() && !t.path().join("next/letsgo").exists());
    }

    #[test]
    fn lets_go_s_records_do_not_go_into_the_game_and_brilliant_diamond_s_do() {
        let t = TestDir::new("goes-on-strip");
        let (_, work, scenery) = folders(&t);
        let made = assets(&work);
        piece(&made.join("models"), "lg-a", &[("a/a.glb", "a")]);
        piece(&made.join("models"), "bd-bd0152", &[("bd0152/bd0152.glb", "b")]);
        piece(&made.join("letsgo_effects"), "lg-e", &[("e.png", "e")]);
        strip(&work);
        assert!(!scenery.join("rooms/.made").exists() && !made.join("letsgo_effects/.made").exists());
        assert!(!made.join("models/.made/lg-a.json").exists() && made.join("models/.made/bd-bd0152.json").is_file());
        assert!(made.join("models/a/a.glb").is_file(), "only records go");
    }

    #[test]
    fn brilliant_diamond_s_records_stay_in_the_game_until_its_import_ends_well() {
        let t = TestDir::new("goes-on-bd");
        let install = t.path().join("install");
        let models = install.join("assets/models");
        bd_begin(&install, "these files");
        piece(&models, "bd-bd0152", &[("bd0152/bd0152.glb", "chikorita")]);
        bd_begin(&install, "these files");
        assert!(models.join(".made/bd-bd0152.json").is_file(), "the same run goes on");
        // Let's Go's import replaces the models folder with its work copy: the unfinished kinds go with it.
        let work = t.path().join("work/models");
        carry_bd(&models, &work);
        assert!(work.join("bd0152/bd0152.glb").is_file() && work.join(".made/bd-bd0152.json").is_file() && work.join(".made/bd.stamp").is_file());
        bd_begin(&install, "other files");
        assert!(!models.join(".made/bd-bd0152.json").exists());
        piece(&models, "bd-bd0152", &[("bd0152/bd0152.glb", "chikorita")]);
        bd_end(&install);
        assert!(!models.join(".made").exists() && models.join("bd0152/bd0152.glb").is_file());
    }

    fn table(rows: &[(&str, &str, &[&str])]) -> Vec<Recipe> {
        let groups = ["letsgo_scenery", "letsgo_rooms", "letsgo_pokemon", "letsgo_effects", "bdsp_pokemon", "letsgo_world"];
        let recipes: Vec<_> = groups.iter().map(|g| {
            let rows: Vec<_> = rows.iter().filter(|r| r.0 == *g).map(|r| serde_json::json!({"id": r.1, "areas": r.2})).collect();
            serde_json::json!({"group": g, "folder": "f", "from": "x", "recipe": 1, "stages": ["s.py"], "rows": rows})
        }).collect();
        crate::notes::recipes_of(&serde_json::json!({"recipes": recipes}).to_string())
    }

    #[test]
    fn a_newer_setup_s_world_rows_forget_the_places_they_name() {
        let t = TestDir::new("goes-on-world");
        let (install, work, scenery) = folders(&t);
        let made = scenery.join("world/.made");
        fs::create_dir_all(&made).unwrap();
        for name in ["town001", "road001"] {
            fs::write(made.join(format!("{name}.json")), b"{}").unwrap();
        }
        let old = table(&[("letsgo_world", "w1", &["all"])]);
        let new = table(&[("letsgo_world", "w1", &["all"]), ("letsgo_world", "w2", &["road001"]), ("letsgo_world", "w3", &["all"])]);
        let kept_stamp = stamp_of(&old, "game", &["a.py"], None, None);
        begin(&work, &install, &kept_stamp);
        keep(&work);
        let a = again(&new, &kept_stamp, &stamp_of(&new, "game", &["a.py"], None, None)).unwrap();
        let next = t.path().join("next");
        assert!(take_as(&install, Some(a), &next));
        // The named place is made again; every other finished place is kept, a row for "all" too (the maker remakes what differs).
        assert!(!next.join("letsgo/world/.made/road001.json").exists() && next.join("letsgo/world/.made/town001.json").is_file());
    }

    #[test]
    fn a_newer_setup_takes_what_no_row_since_names() {
        let t = TestDir::new("goes-on-newer");
        let (install, work, scenery) = folders(&t);
        let old = table(&[("letsgo_scenery", "s1", &["pallet"])]);
        let new = table(&[("letsgo_scenery", "s1", &["pallet"]), ("letsgo_scenery", "s2", &["route1", "battle"]), ("letsgo_rooms", "r1", &["bedroom"]), ("letsgo_pokemon", "p1", &["all"])]);
        fs::write(scenery.join("rooms/.made/kitchen.json"), b"{}").unwrap();
        piece(&assets(&work).join("models"), "lg-a", &[("a/a.glb", "a")]);
        piece(&assets(&work).join("letsgo_effects"), "lg-e", &[("e.png", "e")]);
        let kept_stamp = stamp_of(&old, "game", &["a.py"], Some("pallet"), None);
        begin(&work, &install, &kept_stamp);
        keep(&work);
        // A newer Setup names more maps: everything the older one asked for is still asked for.
        let now = stamp_of(&new, "game", &["a.py"], Some("pallet,route1"), None);
        let a = again(&new, &kept_stamp, &now).unwrap();
        assert_eq!(a, Again { maps: vec!["route1".into()], rooms: vec!["bedroom".into()], folders: vec!["models"], world: vec![] });
        let next = t.path().join("next");
        assert!(take_as(&install, Some(a), &next));
        assert_eq!(fs::read_to_string(next.join("letsgo").join(REMAKE)).unwrap(), r#"["route1"]"#);
        assert!(!next.join("letsgo/rooms/.made/bedroom.json").exists() && next.join("letsgo/rooms/.made/kitchen.json").is_file());
        assert!(!next.join("models").exists() && next.join("letsgo_effects/e.png").is_file());
    }

    #[test]
    fn other_game_files_a_smaller_choice_or_an_older_setup_take_nothing() {
        let old = table(&[("letsgo_scenery", "s1", &["pallet"])]);
        let new = table(&[("letsgo_scenery", "s1", &["pallet"]), ("letsgo_scenery", "s2", &["all"])]);
        let kept_stamp = stamp_of(&old, "game", &["a.py"], Some("pallet,route1"), None);
        assert_eq!(again(&new, &kept_stamp, &stamp_of(&new, "other", &["a.py"], Some("pallet,route1"), None)), None);
        assert_eq!(again(&new, &kept_stamp, &stamp_of(&new, "game", &["a.py"], Some("pallet"), None)), None);
        assert_eq!(again(&old, &stamp_of(&new, "game", &["a.py"], None, None), &stamp_of(&old, "game", &["a.py"], None, None)), None);
        assert_eq!(again(&new, &kept_stamp, &stamp_of(&new, "game", &["a.py"], None, None)).unwrap().maps, ["*"]);
    }

    #[test]
    fn a_newer_setup_takes_brilliant_diamond_s_kinds_no_row_since_names() {
        let t = TestDir::new("goes-on-bd-newer");
        let install = t.path().join("install");
        let models = install.join("assets/models");
        bd_begin_of(&table(&[]), &install, "files");
        piece(&models, "bd-bd0152", &[("bd0152/bd0152.glb", "a")]);
        piece(&models, "bd-bd0282", &[("bd0282/bd0282.glb", "b")]);
        bd_begin_of(&table(&[("bdsp_pokemon", "b1", &["282"])]), &install, "files");
        assert!(models.join(".made/bd-bd0152.json").is_file() && !models.join(".made/bd-bd0282.json").exists());
        // A row for the moves alone changes no model.
        bd_begin_of(&table(&[("bdsp_pokemon", "b1", &["282"]), ("bdsp_pokemon", "m1", &["moves"])]), &install, "files");
        assert!(models.join(".made/bd-bd0152.json").is_file());
        bd_begin_of(&table(&[("bdsp_pokemon", "b1", &["282"]), ("bdsp_pokemon", "m1", &["moves"]), ("bdsp_pokemon", "b2", &["all"])]), &install, "files");
        assert!(!models.join(".made/bd-bd0152.json").exists());
    }

    #[test]
    fn an_uninstalled_game_is_not_written_into() {
        let t = TestDir::new("goes-on-uninstalled");
        let (install, work, _) = folders(&t);
        begin(&work, &install, "s");
        fs::remove_dir_all(&install).unwrap();
        keep(&work);
        assert!(!install.exists());
    }
}
